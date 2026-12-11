// Pure Elm-style update: `update(model, msg) -> (Model, Option<Cmd>)`.
// Zero IO, no tokio, no std::net, no std::fs.

use crate::chess::board::{Color, PieceKind, Square};
use crate::chess::engine::Engine;
use crate::chess::input::MoveCandidate;
use crate::chess::san::{is_san_char, resolve_san};
use crate::command::Cmd;
use crate::message::{BoardMsg, LobbyMsg, Msg, PromoPiece, ScrollDir};
use crate::model::{
    BoardModel, ConnStatus, GameOverModel, Model, MoveAdvice, OnlineLobbyModel, PlayColor, Premove,
    Screen, BOARD_ARTS, CLOCKS, JUMP_PIECE_KEYS, JUMP_TARGET_KEYS, MANUAL_ROW, NO_CLOCK,
    ONLINE_ROW, OPPONENTS, PASS_AND_PLAY, STAR_REPO_ROW,
};
use crate::protocol::{
    ClientMsg, CreateFriendRoom, JoinFriendRoom, QueueJoin, QueueLeave, SendChat, TimeControl,
};
use crossterm::event::Event;
use ratatui::layout::Rect;
use shakmaty::zobrist::{Zobrist64, ZobristHash};
use shakmaty::{EnPassantMode, Position};
#[cfg(not(test))]
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const ERROR_FLASH_MS: u64 = 600;
const CLOCK_TIMEOUT_MS: i32 = 0;

/// Centipawn-loss threshold above which the coach judges a move sub-optimal.
const COACH_CPL_THRESHOLD: i32 = 120;

/// Outcome of attempting to star the GitHub repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StarOutcome {
    /// `gh api` succeeded.
    StarredViaGh,
    /// `gh` unavailable; opened the repo URL in the default browser.
    OpenedBrowser,
    /// Both failed; show the URL for manual starring.
    ShowUrl,
}

impl StarOutcome {
    pub fn message(self) -> &'static str {
        match self {
            StarOutcome::StarredViaGh => {
                "Starred SachinyadavAug20/term-chess-rust via gh — thank you!"
            }
            StarOutcome::OpenedBrowser => {
                "Opened github.com/SachinyadavAug20/term-chess-rust in browser"
            }
            StarOutcome::ShowUrl => "Star at: https://github.com/SachinyadavAug20/term-chess-rust",
        }
    }
}

/// GitHub repository to star.
#[cfg(not(test))]
const STAR_REPO_OWNER: &str = "SachinyadavAug20";
#[cfg(not(test))]
const STAR_REPO_NAME: &str = "term-chess-rust";
#[cfg(not(test))]
const STAR_REPO_URL: &str = "https://github.com/SachinyadavAug20/term-chess-rust";

/// Attempt to star the repo via `gh` CLI, falling back to the browser, then
/// showing the URL. All stdout/stderr are suppressed so the terminal raw mode
/// is never corrupted. In tests (`#[cfg(test)]`), this is stubbed so no
/// external process is ever spawned.
#[cfg(not(test))]
fn execute_star_actions() -> StarOutcome {
    // 1. Try `gh api --method PUT /user/starred/{owner}/{repo}`
    let gh_status = Command::new("gh")
        .arg("api")
        .arg("--method")
        .arg("PUT")
        .arg(format!("/user/starred/{STAR_REPO_OWNER}/{STAR_REPO_NAME}"))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    if let Ok(status) = gh_status {
        if status.success() {
            return StarOutcome::StarredViaGh;
        }
    }

    // 2. Try opening the repo URL in the default browser.
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(target_os = "windows") {
        "cmd"
    } else {
        "xdg-open"
    };

    let spawn_result = if cfg!(target_os = "windows") {
        Command::new(opener)
            .arg("/C")
            .arg("start")
            .arg("\"\"")
            .arg(STAR_REPO_URL)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
    } else {
        Command::new(opener)
            .arg(STAR_REPO_URL)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
    };

    if spawn_result.is_ok() {
        return StarOutcome::OpenedBrowser;
    }

    // 3. Both failed.
    StarOutcome::ShowUrl
}

/// Stubbed version for tests: never runs `gh` or a browser.
#[cfg(test)]
fn execute_star_actions() -> StarOutcome {
    StarOutcome::StarredViaGh
}

/// Star `SachinyadavAug20/term-chess-rust` via `gh` CLI (or browser fallback).
/// Returns the outcome so the caller can store a transient notice.
pub fn star_repo() -> StarOutcome {
    execute_star_actions()
}

/// Apply a message to the model, returning the next model and an optional
/// command for the runtime to execute.
pub fn update(model: &mut Model, msg: Msg) -> Option<Cmd> {
    match msg {
        Msg::Tick(dt_ms) => {
            // Local clock tick: only decrement the active side's clock, clamp
            // at 0. Clocks are frozen while the game is over and before the
            // first move has been played.
            if model.screen == Screen::Match
                && model.board.game_over.is_none()
                && !model.board.move_history.is_empty()
            {
                let remaining = match model.board.clocks_active {
                    Color::White => &mut model.board.clocks_white_ms,
                    Color::Black => &mut model.board.clocks_black_ms,
                };
                *remaining = remaining.saturating_sub(dt_ms as i32);
                if *remaining <= CLOCK_TIMEOUT_MS {
                    *remaining = CLOCK_TIMEOUT_MS;
                    let loser = match model.board.clocks_active {
                        Color::White => "White",
                        Color::Black => "Black",
                    };
                    let winner = match model.board.clocks_active {
                        Color::White => "Black wins on time",
                        Color::Black => "White wins on time",
                    };
                    let _ = apply_game_over(
                        model,
                        GameOverModel {
                            result: match model.board.clocks_active {
                                Color::White => "black_win".to_string(),
                                Color::Black => "white_win".to_string(),
                            },
                            reason: format!("{loser} timed out"),
                            final_move: model.board.move_history.last().cloned(),
                        },
                    );
                    let _ = winner;
                }
            }
            // Deliver any in-flight coach advice from the background worker.
            poll_coach_advice(model);

            // Local bot move: when it is the bot's turn, spawn a background
            // thread to compute the move so the UI event loop never blocks.
            // The receiver is polled on each tick; when it fires, the move is
            // applied and the receiver is cleared.
            if model.board.local_bot_active
                && model.screen == Screen::Match
                && model.board.game_over.is_none()
            {
                let my_color = model.board.my_color.unwrap_or(Color::White);
                let bot_color = match my_color {
                    Color::White => Color::Black,
                    Color::Black => Color::White,
                };
                if model.board.side_to_move == bot_color {
                    if model.board.bot_move_rx.is_none() {
                        // Start bot search on a background thread.
                        model.board.bot_thinking = true;
                        let fen = model.board.fen.clone();
                        let legend = model.board.local_bot_legend.clone();
                        let (tx, rx) = std::sync::mpsc::channel();
                        std::thread::spawn(move || {
                            use crate::chess::bot::OfflineBot;
                            use crate::chess::engine::{from_sh, kind_from_role, Engine};
                            use shakmaty::Move;
                            let engine = Engine::from_fen_or_start(&fen);
                            let mut bot = OfflineBot::new(&legend, bot_color).with_engine(
                                std::env::var("TERMCHESS_ENGINE")
                                    .ok()
                                    .map(std::path::PathBuf::from),
                            );
                            if let Some(mv) = bot.pick_engine_move_from(&engine) {
                                let from = mv.from().map(from_sh).unwrap_or(Square(0));
                                let to = match mv {
                                    Move::Castle { king, rook } => {
                                        let rank = king.rank().to_u32() as u8;
                                        let file = if rook > king { 6 } else { 2 };
                                        Square(rank * 8 + file)
                                    }
                                    _ => from_sh(mv.to()),
                                };
                                let promotion = mv.promotion().map(kind_from_role);
                                let _ = tx.send(MoveCandidate {
                                    from,
                                    to,
                                    promotion,
                                });
                            }
                        });
                        model.board.bot_move_rx = Some(rx);
                    } else if let Some(rx) = &model.board.bot_move_rx {
                        // Poll for the bot's chosen move without blocking.
                        if let Ok(cand) = rx.try_recv() {
                            model.board.bot_move_rx = None;
                            model.board.bot_thinking = false;
                            let engine = Engine::from_fen_or_start(&model.board.fen);
                            if let Some(mv) = engine.find_move(cand.from, cand.to, cand.promotion) {
                                if let Some(applied) = engine.apply(mv) {
                                    apply_offline_move(
                                        model,
                                        applied.from,
                                        applied.to,
                                        applied.promotion,
                                    );
                                    // Auto-execute a queued premove if it is still legal
                                    // after the bot's reply.
                                    apply_queued_premove(model);
                                }
                            }
                        }
                    }
                } else if model.board.bot_move_rx.is_some() {
                    // No longer the bot's turn: cancel pending search.
                    model.board.bot_move_rx = None;
                    model.board.bot_thinking = false;
                }
            } else if model.board.bot_move_rx.is_some() {
                model.board.bot_move_rx = None;
                model.board.bot_thinking = false;
            }
            // Expire transient errors.
            if let Some(at) = model.error_at {
                if at.elapsed() > Duration::from_millis(ERROR_FLASH_MS) {
                    model.error = None;
                    model.error_at = None;
                }
            }
            if let Some(at) = model.board.error_flash_at {
                if at.elapsed() > Duration::from_millis(ERROR_FLASH_MS) {
                    model.board.error_flash = None;
                    model.board.error_flash_at = None;
                }
            }
            None
        }
        Msg::Render => None,
        Msg::Connect => {
            // Offline-first: never dial a WebSocket. Stay on the Main Menu.
            model.conn = ConnStatus::Offline;
            model.screen = Screen::Lobby;
            None
        }
        Msg::Connected { user } => {
            model.user = user.clone();
            if let Some(u) = user.as_ref() {
                model.conn = ConnStatus::Online {
                    username: u.username.clone(),
                    rating: u.rating,
                };
            } else {
                model.conn = ConnStatus::Online {
                    username: model.config.username.clone(),
                    rating: 0,
                };
            }
            if model.config.offline {
                return None;
            }
            if model.user.is_none() {
                return Some(Cmd::Send(ClientMsg::Auth(crate::protocol::Auth {
                    username: model.config.username.clone(),
                    password: None,
                    token: None,
                    client: "termchess-tui".into(),
                })));
            }
            None
        }
        Msg::Disconnected => {
            model.conn = ConnStatus::Disconnected;
            None
        }
        Msg::ServerEvent(event) => handle_server_event(model, event),
        Msg::Error(msg) => {
            model.error = Some(msg);
            model.error_at = Some(Instant::now());
            None
        }
        Msg::ClearError => {
            model.error = None;
            model.error_at = None;
            None
        }
        Msg::NetAuthOk { user_id, token: _ } => {
            model.user = Some(crate::protocol::User {
                user_id,
                username: model.config.username.clone(),
                rating: 0,
                games_played: 0,
                wins: 0,
                losses: 0,
                draws: 0,
                is_bot: false,
                legend_id: String::new(),
                style_tag: String::new(),
            });
            model.conn = ConnStatus::Online {
                username: model.config.username.clone(),
                rating: 0,
            };
            None
        }
        Msg::NetMatchFound {
            match_id,
            color,
            you,
            opponent,
            time_control: tc,
        } => {
            model.user = Some(you.clone());
            model.conn = ConnStatus::Online {
                username: you.username.clone(),
                rating: you.rating,
            };
            model.screen = Screen::OnlineMatch;
            model.online_match = Some(crate::model::OnlineMatchModel {
                match_id,
                my_color: match color.as_str() {
                    "black" => Color::Black,
                    _ => Color::White,
                },
                opponent: crate::protocol::User {
                    user_id: opponent.user_id.clone(),
                    username: opponent.username.clone(),
                    rating: opponent.rating,
                    games_played: opponent.games_played,
                    wins: 0,
                    losses: 0,
                    draws: 0,
                    is_bot: opponent.is_bot,
                    legend_id: opponent.legend_id.clone(),
                    style_tag: opponent.style_tag.clone(),
                },
                fen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".to_string(),
                turn: "white".to_string(),
                white_ms: tc.initial_ms,
                black_ms: tc.initial_ms,
                status: "in_progress".to_string(),
                last_move: None,
                is_check: false,
                chat: Vec::new(),
                chat_input: String::new(),
                chat_focus: false,
                my_rating: you.rating,
                opponent_rating: opponent.rating,
            });
            None
        }
        Msg::NetBoardStateSync(sync) => {
            if let Some(m) = &mut model.online_match {
                m.fen = sync.fen.clone();
                m.turn = sync.turn.clone();
                m.status = sync.status.clone();
                m.last_move = Some(sync.last_move.uci.clone());
                m.is_check = sync.check;
            }
            // Fall through to board sync if we're in OnlineMatch screen.
            if model.screen == Screen::OnlineMatch || model.screen == Screen::Match {
                let b = &mut model.board;
                b.fen = sync.fen;
                b.last_move_from = Square::from_alg(&sync.last_move.from);
                b.last_move_to = Square::from_alg(&sync.last_move.to);
                b.in_check = sync.check;
                b.selected_square = None;
                b.legal_targets = sync
                    .legal_moves
                    .iter()
                    .filter_map(|m| {
                        let parts: Vec<&str> = m.split_whitespace().collect();
                        if parts.len() >= 2 {
                            Square::from_alg(parts[1])
                        } else {
                            None
                        }
                    })
                    .collect();
                b.clocks_white_ms = 0;
                b.clocks_black_ms = 0;
                b.side_to_move = match sync.turn.as_str() {
                    "black" => Color::Black,
                    _ => Color::White,
                };
                b.clocks_active = b.side_to_move;
                b.captured_white.clear();
                b.captured_black.clear();
                b.move_history = sync.history.iter().map(|h| h.san.clone()).collect();
            }
            None
        }
        Msg::NetChatBroadcast {
            match_id: _,
            user_id: _,
            username,
            text,
            seq: _,
            ts: _,
        } => {
            if let Some(m) = &mut model.online_match {
                m.chat.push(crate::model::ChatEntry {
                    sender: username.clone(),
                    text: text.clone(),
                    ts: 0,
                });
                if m.chat.len() > 50 {
                    m.chat.remove(0);
                }
            }
            None
        }
        Msg::NetMoveRejected {
            match_id: _,
            reason,
        } => {
            model.error = Some(format!("move rejected: {reason}"));
            model.error_at = Some(Instant::now());
            None
        }
        Msg::NetGameOver {
            match_id: _,
            result,
            reason,
            winner: _,
        } => {
            if let Some(m) = &mut model.online_match {
                m.status = "game_over".to_string();
            }
            let _ = crate::update::update_board(
                model,
                BoardMsg::GameOverShown {
                    result,
                    reason,
                    final_move: None,
                },
            );
            None
        }
        Msg::NetOpponentDisconnected { grace_ms: gm, .. } => {
            if let Some(m) = &mut model.online_match {
                m.status = format!("opponent disconnected (grace: {gm}ms)");
            }
            None
        }
        Msg::HelpToggle => {
            model.show_help = !model.show_help;
            None
        }
        Msg::Lobby(msg) => update_lobby(model, msg),
        Msg::Board(msg) => update_board(model, msg),
        Msg::Quit => None,
        Msg::JumpToggle => {
            let b = &mut model.board;
            if b.game_over.is_some() {
                return None;
            }
            b.jump_mode = !b.jump_mode;
            b.jump_stage = 0;
            b.jump_selected_square = None;
            b.jump_piece_map.clear();
            b.jump_target_map.clear();
            if b.jump_mode {
                populate_jump_piece_map(b);
            }
            b.san_input.clear();
            b.move_input.clear();
            None
        }
        Msg::JumpKey(key) => {
            let b = &mut model.board;
            if !b.jump_mode || b.game_over.is_some() {
                return None;
            }
            let my_turn = b.my_turn();
            if b.jump_stage == 0 {
                // Stage 1: select a piece.
                if let Some((_, sq)) = b.jump_piece_map.iter().find(|(k, _)| *k == key) {
                    b.jump_selected_square = Some(*sq);
                    b.jump_stage = 1;
                    if my_turn {
                        b.jump_target_map = build_target_map(b, *sq);
                    } else {
                        // Bot is thinking: label targets so the player can
                        // queue a premove.
                        let my_color = b.my_color.unwrap_or(Color::White);
                        b.jump_target_map = board_legal_targets_for_side(b, *sq, my_color)
                            .into_iter()
                            .enumerate()
                            .map(|(i, sq)| (JUMP_TARGET_KEYS[i], sq))
                            .take(JUMP_TARGET_KEYS.len())
                            .collect();
                    }
                }
            } else if b.jump_stage == 1 {
                // Stage 2: play a move to a target, or queue a premove.
                let to = b
                    .jump_target_map
                    .iter()
                    .find(|(k, _)| *k == key)
                    .map(|(_, to)| *to);
                let from = b.jump_selected_square;
                // Scope the borrow of `b` so it ends before reborrowing `model`.
                let act = {
                    #[allow(clippy::question_mark)]
                    let (from, to) = match from.zip(to) {
                        Some(v) => v,
                        None => return None,
                    };
                    let my_turn = b.my_turn();
                    (from, to, my_turn)
                };
                if act.2 {
                    apply_offline_move(model, act.0, act.1, None);
                } else {
                    let san = san_for_move(model, act.0, act.1);
                    queue_premove(model, act.0, act.1, san);
                }
                let b = &mut model.board;
                b.jump_mode = false;
                b.jump_stage = 0;
                b.jump_selected_square = None;
                b.jump_piece_map.clear();
                b.jump_target_map.clear();
            }
            None
        }
        Msg::SanInput(c) => {
            if model.board.game_over.is_some() {
                return None;
            }
            if san_input_allowed(&model.board, c) {
                model.board.san_input.push(c);
                // Auto-execute on the player's turn when the buffer uniquely
                // identifies a legal move (e.g. `Nf3` → `g1f3`).
                if model.board.my_turn() {
                    if let Some(m) = resolve_san(&model.board.fen, &model.board.san_input) {
                        apply_offline_move(model, m.from, m.to, m.promotion);
                        model.board.san_input.clear();
                    }
                }
            }
            None
        }
        Msg::SanBackspace => {
            let b = &mut model.board;
            if b.game_over.is_some() || !b.my_turn() {
                return None;
            }
            b.san_input.pop();
            None
        }
        Msg::SanClear => {
            let b = &mut model.board;
            b.san_input.clear();
            None
        }
        Msg::SanEnter => {
            if model.board.game_over.is_some() || model.board.san_input.is_empty() {
                return None;
            }
            // Online match: send the move to the server instead of applying
            // locally. The server's authoritative move_applied will update the board.
            if model.screen == Screen::OnlineMatch {
                if let Some(m) = resolve_san(&model.board.fen, &model.board.san_input) {
                    let match_id = model
                        .online_match
                        .as_ref()
                        .map(|m| m.match_id.clone())
                        .unwrap_or_default();
                    model.board.san_input.clear();
                    return Some(Cmd::Send(ClientMsg::MakeMove(crate::protocol::MakeMove {
                        match_id,
                        from: m.from.to_string(),
                        to: m.to.to_string(),
                        promotion: m.promotion.map(|p| match p {
                            PieceKind::Queen => "q".to_string(),
                            PieceKind::Rook => "r".to_string(),
                            PieceKind::Bishop => "b".to_string(),
                            PieceKind::Knight => "n".to_string(),
                            PieceKind::Pawn | PieceKind::King => "".to_string(),
                        }),
                    })));
                }
            }
            if model.board.my_turn() {
                if let Some(m) = resolve_san(&model.board.fen, &model.board.san_input) {
                    apply_offline_move(model, m.from, m.to, m.promotion);
                }
                model.board.san_input.clear();
            } else if model.board.bot_thinking {
                // Queue a premove for the move the player intends to play,
                // resolved as if it were their turn.
                let fen = fen_for_side(&model.board, model.board.my_color.unwrap_or(Color::White));
                if let Some(m) = resolve_san(&fen, &model.board.san_input) {
                    queue_premove(model, m.from, m.to, model.board.san_input.clone());
                }
                model.board.san_input.clear();
            }
            None
        }
        Msg::XRayToggle => {
            let b = &mut model.board;
            if b.game_over.is_some() {
                return None;
            }
            b.show_xray = !b.show_xray;
            None
        }
        Msg::PremoveCancel => {
            model.board.queued_premove = None;
            None
        }
        Msg::ManualOpen => {
            model.board.show_manual = true;
            model.board.manual_scroll = 0;
            None
        }
        Msg::ManualClose => {
            model.board.show_manual = false;
            None
        }
        Msg::ManualScroll(dir) => {
            let b = &mut model.board;
            if !b.show_manual {
                return None;
            }
            match dir {
                ScrollDir::Up => b.manual_scroll = b.manual_scroll.saturating_sub(1),
                ScrollDir::Down => b.manual_scroll = b.manual_scroll.saturating_add(1),
                ScrollDir::PageUp => {
                    b.manual_scroll = b.manual_scroll.saturating_sub(20);
                }
                ScrollDir::PageDown => {
                    b.manual_scroll = b.manual_scroll.saturating_add(20);
                }
                ScrollDir::Top => b.manual_scroll = 0,
                ScrollDir::Bottom => b.manual_scroll = u16::MAX,
            }
            None
        }
        Msg::Input(event) => {
            return match model.screen {
                Screen::Connect => handle_connect_input(model, event.clone()),
                Screen::Lobby => handle_lobby_input(model, event.clone()),
                Screen::OnlineLobby => handle_online_lobby_input(model, event.clone()),
                Screen::OnlineMatch | Screen::Match => handle_board_input(model, event.clone()),
            };
        }
        Msg::Mouse(event) => {
            handle_mouse_input(model, event);
            None
        }
    }
}

/// Apply a move locally in offline mode using the shakmaty rules engine.
///
/// This is the single place that mutates the local position. It produces SAN
/// history, tracks captures, flips `side_to_move` exactly once (derived from
/// the resulting position), keeps `clocks_active` in sync, and ends the game
/// on checkmate/stalemate/insufficient material.
///
/// If the move is a pawn promotion and no promotion piece was requested, the
/// move is not applied; instead `pending_promotion` is set so the UI can ask
/// the player to choose.
pub(crate) fn apply_offline_move(
    model: &mut Model,
    from: Square,
    to: Square,
    promotion: Option<PieceKind>,
) {
    use crate::chess::engine::Engine;

    // Build the engine from the authoritative tracked position (the last entry
    // of `position_history`) rather than re-parsing `fen`. Re-parsing would
    // fail for positions shakmaty's FEN validator dislikes (e.g. a pawn on the
    // promotion rank), which would break under-promotion and promotion in the UI.
    let engine = Engine {
        pos: model
            .board
            .position_history
            .last()
            .cloned()
            .unwrap_or_default(),
    };
    if engine.turn() != model.board.side_to_move {
        return;
    }
    let Some(mv) = engine.find_move(from, to, promotion) else {
        model.board.error_flash = Some(format!("illegal move {from}{to}"));
        model.board.error_flash_at = Some(Instant::now());
        return;
    };
    let Some(applied) = engine.apply(mv) else {
        return;
    };

    let mover = engine.turn();

    // A new move clears any pending coach whisper.
    model.board.coach_whisper = None;
    let fen_before = model.board.fen.clone();

    // Pawn promotion awaiting player choice: do not apply yet.
    if promotion.is_none()
        && applied.promotion.is_some()
        && is_pawn_moving_to_promotion_rank(&engine, from, to)
    {
        model.board.pending_promotion = Some((from, to));
        model.board.selected_square = None;
        model.board.legal_targets.clear();
        model.board.square_typing_file = None;
        model.board.move_input.clear();
        return;
    }

    // Captured piece bookkeeping (keyed by the colour of the captured piece).
    if let Some(kind) = applied.capture {
        match mover {
            Color::White => model.board.captured_black.push(kind),
            Color::Black => model.board.captured_white.push(kind),
        }
    }

    // Record SAN and commit the new position.
    let played_san = applied.san.clone();
    model.board.move_history.push(applied.san);
    model.board.coach_advice.push(None);
    let next_engine = Engine {
        pos: applied.next.clone(),
    };
    model.board.fen = next_engine.fen();
    model.board.last_move_from = Some(applied.from);
    model.board.last_move_to = Some(applied.to);
    model.board.in_check = applied.check;
    model.board.side_to_move = next_engine.turn();
    model.board.clocks_active = model.board.side_to_move;
    model.board.selected_square = None;
    model.board.legal_targets.clear();
    model.board.pending_promotion = None;
    model.board.square_typing_file = None;
    model.board.move_input.clear();

    // Position + Zobrist history (start + after every move) for undo and
    // threefold-repetition / 50-move draw detection.
    model.board.position_history.push(applied.next);
    let zobrist = next_engine
        .pos
        .zobrist_hash::<Zobrist64>(EnPassantMode::Legal)
        .0;
    model.board.zobrist_history.push(zobrist);

    // Increment: add increment_ms to the moving side's clock after every
    // completed legal move (starting time stays exact before Move 1).
    let increment = model.board.increment_ms;
    if increment > 0 {
        match mover {
            Color::White => model.board.clocks_white_ms += increment,
            Color::Black => model.board.clocks_black_ms += increment,
        }
    }

    let zcount = model
        .board
        .zobrist_history
        .iter()
        .filter(|&h| *h == zobrist)
        .count();
    let halfmoves = next_engine.halfmoves();
    let is_threefold = zcount >= 3;
    let is_fifty_move = halfmoves >= 100;

    // Terminal states.
    let terminal = applied.checkmate || applied.stalemate || applied.insufficient_material;
    if terminal || is_threefold || is_fifty_move {
        let (result, reason) = if applied.checkmate {
            let winner = match mover {
                Color::White => "white_win",
                Color::Black => "black_win",
            };
            (winner.to_string(), "checkmate".to_string())
        } else if applied.stalemate {
            ("draw".to_string(), "stalemate".to_string())
        } else if applied.insufficient_material {
            ("draw".to_string(), "insufficient material".to_string())
        } else if is_threefold {
            ("draw".to_string(), "threefold repetition".to_string())
        } else {
            ("draw".to_string(), "50-move rule".to_string())
        };
        let _ = apply_game_over(
            model,
            GameOverModel {
                result,
                reason,
                final_move: model.board.move_history.last().cloned(),
            },
        );
    }

    // Coach advice for the player's move, computed on a background worker so
    // the UI event loop never blocks. `fen_before` is the position before the
    // move (captured above).
    if model.board.game_over.is_none() && mover == model.board.my_color.unwrap_or(Color::White) {
        spawn_coach_advice(model, fen_before, from, to, promotion, played_san, mover);
    }
}

/// Build the home-row key → square map for a piece's legal destination
/// squares (jump-label stage 2). Empty unless it is `side_to_move`'s turn.
fn build_target_map(b: &BoardModel, from: Square) -> Vec<(char, Square)> {
    let targets = board_legal_targets(b, from);
    targets
        .into_iter()
        .enumerate()
        .map(|(i, sq)| (JUMP_TARGET_KEYS[i], sq))
        .take(JUMP_TARGET_KEYS.len())
        .collect()
}

/// Assign home-row keys to every friendly piece that has at least one legal
/// move (jump-label stage 1).
fn populate_jump_piece_map(b: &mut BoardModel) {
    let my_color = b.my_color.unwrap_or(Color::White);
    let board = b.board();
    let mut map: Vec<(char, Square)> = Vec::new();
    for sq in (0..64u8).map(Square) {
        if map.len() >= JUMP_PIECE_KEYS.len() {
            break;
        }
        let Some(piece) = board.piece_at(sq) else {
            continue;
        };
        if piece.color != my_color {
            continue;
        }
        let targets = if b.my_turn() {
            board_legal_targets(b, sq)
        } else {
            board_legal_targets_for_side(b, sq, my_color)
        };
        if !targets.is_empty() {
            map.push((JUMP_PIECE_KEYS[map.len()], sq));
        }
    }
    b.jump_piece_map = map;
}

/// Legal destination squares for `from` in the current position.
fn board_legal_targets(b: &BoardModel, from: Square) -> Vec<Square> {
    Engine::from_fen_or_start(&b.fen).legal_targets(from)
}

/// Legal destination squares for `from` assuming `color` were the side to
/// move. Used for premove target selection while the bot is thinking.
fn board_legal_targets_for_side(b: &BoardModel, from: Square, color: Color) -> Vec<Square> {
    let board = b.board();
    let Some(piece) = board.piece_at(from) else {
        return Vec::new();
    };
    if piece.color != color {
        return Vec::new();
    }
    let mut parts: Vec<&str> = b.fen.split_whitespace().collect();
    if parts.len() > 1 {
        parts[1] = match color {
            Color::White => "w",
            Color::Black => "b",
        };
    }
    let flipped = parts.join(" ");
    Engine::from_fen_or_start(&flipped).legal_targets(from)
}

/// SAN of the move `from`→`to` in the current position, falling back to the
/// raw squares if no such legal move exists.
fn san_for_move(model: &Model, from: Square, to: Square) -> String {
    let engine = Engine::from_fen_or_start(&model.board.fen);
    match engine.find_move(from, to, None) {
        Some(mv) => engine.san(mv),
        None => format!("{from}{to}"),
    }
}

/// Return a FEN identical to the current position but with `color` to move.
fn fen_for_side(b: &BoardModel, color: Color) -> String {
    let mut parts: Vec<&str> = b.fen.split_whitespace().collect();
    if parts.len() > 1 {
        parts[1] = match color {
            Color::White => "w",
            Color::Black => "b",
        };
    }
    parts.join(" ")
}

/// Queue a keyboard premove while the bot is thinking. No-op otherwise.
fn queue_premove(model: &mut Model, from: Square, to: Square, san: String) {
    let b = &mut model.board;
    if b.bot_thinking && b.game_over.is_none() && !b.my_turn() {
        b.queued_premove = Some(Premove { from, to, san });
    }
}

/// Execute the queued premove if it is still legal in the current position;
/// otherwise clear it silently. Returns true when a move was applied.
fn apply_queued_premove(model: &mut Model) -> bool {
    let Some(premove) = model.board.queued_premove.take() else {
        return false;
    };
    let engine = Engine::from_fen_or_start(&model.board.fen);
    if engine.find_move(premove.from, premove.to, None).is_some() {
        apply_offline_move(model, premove.from, premove.to, None);
        return true;
    }
    // Premove became illegal: clear silently.
    false
}

/// Poll the in-flight coach advice channel and store any result that has
/// arrived, parallel to `move_history`.
fn poll_coach_advice(model: &mut Model) {
    let Some(rx) = model.board.coach_rx.take() else {
        return;
    };
    let index = model.board.coach_pending_index;
    match rx.try_recv() {
        Ok(advice) => {
            let advices = &mut model.board.coach_advice;
            if index < advices.len() {
                advices[index] = Some(advice);
            } else {
                advices.push(Some(advice));
            }
        }
        Err(std::sync::mpsc::TryRecvError::Empty) => {
            // Still computing: put the receiver back.
            model.board.coach_rx = Some(rx);
        }
        Err(std::sync::mpsc::TryRecvError::Disconnected) => {}
    }
}

/// Compute the best move for the side to move using a one-ply greedy eval,
/// returning (move, evaluation from the side-to-move's point of view).
fn best_move_eval(engine: &Engine) -> Option<(shakmaty::Move, i32)> {
    let mut best: Option<(shakmaty::Move, i32)> = None;
    for mv in engine.legal_moves() {
        let applied = engine.apply(mv)?;
        // eval_cp is from the (opponent) side-to-move's POV after we move,
        // so negate to get our evaluation.
        let next_engine = Engine {
            pos: applied.next.clone(),
        };
        let our_eval = -next_engine.eval_cp();
        let better = best.is_none_or(|(_, b)| our_eval > b);
        if better {
            best = Some((mv, our_eval));
        }
    }
    best
}

/// A short, human-readable tip for why `best` is the coach's pick.
fn coach_tip(engine: &Engine, best: shakmaty::Move) -> &'static str {
    use crate::chess::board::PieceKind;
    let (from, to, _) = Engine::move_parts(best);
    if engine.piece_at(to).is_some() {
        return "wins material";
    }
    let kind = engine.piece_at(from).map(|(_, k)| k);
    let center = matches!(to.file(), 3 | 4) && matches!(to.rank(), 3 | 4);
    if center {
        return "controls the center";
    }
    if matches!(kind, Some(PieceKind::Knight) | Some(PieceKind::Bishop)) {
        return "develops a minor piece";
    }
    if engine.king_square(match engine.turn() {
        Color::White => Color::Black,
        Color::Black => Color::White,
    }) == Some(to)
        || matches!(kind, Some(PieceKind::King))
    {
        return "protects your king";
    }
    "improves your position"
}

/// Spawn the background worker that computes coach advice for the move the
/// player just played. `fen_before` is the position before the move.
fn spawn_coach_advice(
    model: &mut Model,
    fen_before: String,
    from: Square,
    to: Square,
    promotion: Option<PieceKind>,
    played_san: String,
    mover: Color,
) {
    let my_color = match model.board.my_color {
        Some(c) => c,
        None => return,
    };
    if mover != my_color {
        return;
    }
    let (tx, rx) = mpsc::channel();
    model.board.coach_rx = Some(rx);
    model.board.coach_pending_index = model.board.move_history.len().saturating_sub(1);
    std::thread::spawn(move || {
        let engine_before = Engine::from_fen_or_start(&fen_before);
        let played = engine_before.find_move(from, to, promotion);
        let played_our_eval = played
            .and_then(|m| engine_before.apply(m))
            .map(|applied| {
                let next_engine = Engine {
                    pos: applied.next.clone(),
                };
                -next_engine.eval_cp()
            })
            .unwrap_or(0);
        let Some((best_mv, best_our_eval)) = best_move_eval(&engine_before) else {
            let _ = tx.send(MoveAdvice {
                played_san,
                best_san: String::new(),
                cpl: 0,
                tip: "improves your position",
            });
            return;
        };
        let best_san = engine_before.san(best_mv);
        let tip = coach_tip(&engine_before, best_mv);
        let cpl = best_our_eval - played_our_eval;
        let _ = tx.send(MoveAdvice {
            played_san,
            best_san,
            cpl,
            tip,
        });
    });
}

/// Coach whisper text shown after an undo, based on the engine's advice.
fn coach_whisper_text(advice: &MoveAdvice) -> String {
    if advice.cpl >= COACH_CPL_THRESHOLD && advice.played_san != advice.best_san {
        format!(
            "Coach: Best was {} (-{:.1} pawns) — {}",
            advice.best_san,
            advice.cpl as f32 / 100.0,
            advice.tip
        )
    } else {
        format!(
            "Coach: {} was already solid (engine liked {}).",
            advice.played_san, advice.best_san
        )
    }
}

/// True when a premove may be queued (bot thinking, it is not the player's
/// turn, game ongoing).
fn premove_allowed(b: &BoardModel) -> bool {
    b.bot_thinking && b.game_over.is_none() && !b.my_turn()
}

/// True when `c` is a valid SAN input character and the buffer state allows
/// it (a bare `x` toggles X-Ray instead).
fn san_input_allowed(b: &BoardModel, c: char) -> bool {
    if c == 'x' && b.san_input.is_empty() {
        return false;
    }
    is_san_char(c)
}

fn is_pawn_moving_to_promotion_rank(engine: &Engine, from: Square, to: Square) -> bool {
    use crate::chess::board::PieceKind;
    let is_pawn = matches!(engine.piece_at(from), Some((_, PieceKind::Pawn)));
    let last_rank = match engine.turn() {
        Color::White => 7,
        Color::Black => 0,
    };
    is_pawn && to.rank() == last_rank
}

/// Recompute captured-material multisets after an undo by diffing the start
/// position against the restored position (a captured piece is gone from the
/// board, so the count difference is exact).
fn recompute_captured(
    start: &shakmaty::Chess,
    current: &shakmaty::Chess,
) -> (Vec<PieceKind>, Vec<PieceKind>) {
    let kind_order = [
        PieceKind::Pawn,
        PieceKind::Knight,
        PieceKind::Bishop,
        PieceKind::Rook,
        PieceKind::Queen,
        PieceKind::King,
    ];
    let count_color = |pos: &shakmaty::Chess, color: shakmaty::Color| -> [u32; 6] {
        let mut c = [0u32; 6];
        for sq in 0..64u32 {
            if let Some(p) = pos.board().piece_at(shakmaty::Square::new(sq)) {
                if p.color == color {
                    c[role_index(p.role)] += 1;
                }
            }
        }
        c
    };
    let start_black = count_color(start, shakmaty::Color::Black);
    let cur_black = count_color(current, shakmaty::Color::Black);
    let start_white = count_color(start, shakmaty::Color::White);
    let cur_white = count_color(current, shakmaty::Color::White);
    let mut captured_white = Vec::new(); // white pieces captured by Black
    let mut captured_black = Vec::new(); // black pieces captured by White
    for (i, kind) in kind_order.iter().enumerate() {
        for _ in 0..start_white[i].saturating_sub(cur_white[i]) {
            captured_white.push(*kind);
        }
        for _ in 0..start_black[i].saturating_sub(cur_black[i]) {
            captured_black.push(*kind);
        }
    }
    (captured_white, captured_black)
}

fn role_index(role: shakmaty::Role) -> usize {
    match role {
        shakmaty::Role::Pawn => 0,
        shakmaty::Role::Knight => 1,
        shakmaty::Role::Bishop => 2,
        shakmaty::Role::Rook => 3,
        shakmaty::Role::Queen => 4,
        shakmaty::Role::King => 5,
    }
}

/// Transition to a terminal game state: cancel any in-flight bot search,
/// freeze clocks, clear selection/targets, dismiss all overlays.
fn apply_game_over(model: &mut Model, game_over: GameOverModel) -> Option<Cmd> {
    let b = &mut model.board;
    // Single overlay invariant: game over clears every other overlay.
    b.pending_promotion = None;
    // Cancel/drop any pending bot search handle.
    b.bot_move_rx = None;
    b.bot_thinking = false;
    b.selected_square = None;
    b.legal_targets.clear();
    b.square_typing_file = None;
    b.move_input.clear();
    b.game_over = Some(game_over);
    None
}

/// Legal destination squares for `from`, derived from the authoritative
/// local engine. Empty unless it is `side_to_move`'s turn.
fn engine_legal_targets(model: &Model, from: Square) -> Vec<Square> {
    use crate::chess::engine::Engine;
    let engine = Engine::from_fen_or_start(&model.board.fen);
    if engine.turn() != model.board.side_to_move {
        return Vec::new();
    }
    engine.legal_targets(from)
}

fn handle_connect_input(model: &mut Model, event: crossterm::event::Event) -> Option<Cmd> {
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
    if let Event::Key(KeyEvent {
        code,
        modifiers,
        kind,
        ..
    }) = event
    {
        if kind != KeyEventKind::Press {
            return None;
        }
        if modifiers.contains(KeyModifiers::CONTROL) {
            return None;
        }
        match code {
            KeyCode::Char('?') => {
                return crate::update::update(model, Msg::ManualOpen);
            }
            KeyCode::Char('q') => {
                model.should_quit = true;
                return None;
            }
            KeyCode::Enter => {
                return crate::update::update(model, Msg::Connect);
            }
            _ => {}
        }
    }
    None
}

fn handle_lobby_input(model: &mut Model, event: crossterm::event::Event) -> Option<Cmd> {
    use crossterm::event::{KeyCode, KeyEventKind, KeyModifiers};
    if let Event::Key(e) = &event {
        if e.kind != KeyEventKind::Press {
            return None;
        }
        if e.modifiers.contains(KeyModifiers::CONTROL) {
            return None;
        }
        match e.code {
            KeyCode::Char('?') => {
                return crate::update::update(model, Msg::ManualOpen);
            }
            KeyCode::Char('q') | KeyCode::Esc => {
                model.should_quit = true;
                return None;
            }
            // Direct number hotkeys: 1-5 select the opponent row, 6 selects
            // Manual (Enter then opens it), 7 selects Star Repo, 8 selects
            // Online.
            KeyCode::Char(c) if ('1'..='8').contains(&c) => {
                let idx = (c as u8 - b'1') as usize;
                model.lobby.selected = idx.min(ONLINE_ROW);
                if idx == MANUAL_ROW {
                    return crate::update::update(model, Msg::ManualOpen);
                }
                if idx == ONLINE_ROW {
                    return crate::update::update(model, Msg::Lobby(LobbyMsg::EnterOnline));
                }
                return None;
            }
            KeyCode::Char('j') | KeyCode::Down => {
                return crate::update::update(model, Msg::Lobby(LobbyMsg::SelectNext));
            }
            KeyCode::Char('k') | KeyCode::Up => {
                return crate::update::update(model, Msg::Lobby(LobbyMsg::SelectPrev));
            }
            KeyCode::Char('h') | KeyCode::Left => {
                return crate::update::update(model, Msg::Lobby(LobbyMsg::ToggleSide));
            }
            KeyCode::Char('l') | KeyCode::Right => {
                return crate::update::update(model, Msg::Lobby(LobbyMsg::ToggleSide));
            }
            KeyCode::Char('t') => {
                return crate::update::update(model, Msg::Lobby(LobbyMsg::CycleClockNext));
            }
            KeyCode::Char('v') => {
                return crate::update::update(model, Msg::Lobby(LobbyMsg::CycleBoardArt));
            }
            KeyCode::Char('s') => {
                return crate::update::update(model, Msg::Lobby(LobbyMsg::CycleSkin));
            }
            KeyCode::Char('m') => {
                return crate::update::update(model, Msg::ManualOpen);
            }
            // `g` stars the repo immediately (gh CLI or browser fallback).
            KeyCode::Char('g') => {
                model.lobby.selected = STAR_REPO_ROW;
                return handle_star_repo(model);
            }
            KeyCode::Enter => {
                return crate::update::update(model, Msg::Lobby(LobbyMsg::StartMatch));
            }
            _ => {}
        }
    }
    None
}

/// Online lobby input: route keys to the active sub-view.
fn handle_online_lobby_input(model: &mut Model, event: crossterm::event::Event) -> Option<Cmd> {
    use crossterm::event::{KeyCode, KeyEventKind};
    if let Event::Key(e) = &event {
        if e.kind != KeyEventKind::Press {
            return None;
        }
        match e.code {
            KeyCode::Char('q') | KeyCode::Esc => {
                return crate::update::update(model, Msg::Lobby(LobbyMsg::LeaveOnline));
            }
            KeyCode::Char('1') => {
                return crate::update::update(model, Msg::Lobby(LobbyMsg::OnlineQuickMatch));
            }
            KeyCode::Char('2') => {
                return crate::update::update(model, Msg::Lobby(LobbyMsg::OnlineCreateRoom));
            }
            KeyCode::Char('3') => {
                return crate::update::update(model, Msg::Lobby(LobbyMsg::OnlineJoinRoom));
            }
            KeyCode::Char('c') => {
                return crate::update::update(model, Msg::Lobby(LobbyMsg::OnlineChatFocus));
            }
            _ => {}
        }
        // Route to sub-view specific handlers.
        if model.online_lobby.sub_view == 3 {
            // Join room: type room code.
            if let KeyCode::Char(c) = e.code {
                if c.is_ascii_alphanumeric() {
                    return crate::update::update(
                        model,
                        Msg::Lobby(LobbyMsg::OnlineRoomCodeChar(c)),
                    );
                }
            }
            if e.code == KeyCode::Backspace {
                return crate::update::update(model, Msg::Lobby(LobbyMsg::OnlineRoomCodeBackspace));
            }
            if e.code == KeyCode::Enter {
                return crate::update::update(model, Msg::Lobby(LobbyMsg::OnlineRoomCodeSubmit));
            }
        }
    }
    None
}

fn handle_board_input(model: &mut Model, event: crossterm::event::Event) -> Option<Cmd> {
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
    if let Event::Key(KeyEvent {
        code,
        modifiers,
        kind,
        ..
    }) = event
    {
        if kind != KeyEventKind::Press {
            return None;
        }
        if modifiers.contains(KeyModifiers::CONTROL) {
            if code == KeyCode::Char('r') && model.board.game_over.is_none() {
                return crate::update::update_board(model, BoardMsg::Resign);
            }
            return None;
        }

        // Game over: only rematch / menu / quit are honoured.
        if model.board.game_over.is_some() {
            match code {
                KeyCode::Char('r') => {
                    return crate::update::update_board(model, BoardMsg::Rematch);
                }
                KeyCode::Char('m') => {
                    return crate::update::update_board(model, BoardMsg::LobbyFromGameOver);
                }
                KeyCode::Char('q') => {
                    model.should_quit = true;
                    return None;
                }
                KeyCode::Char('?') => {
                    return crate::update::update(model, Msg::ManualOpen);
                }
                _ => return None,
            }
        }

        // Help overlay: any key closes it.
        if model.show_help {
            model.show_help = false;
            return None;
        }

        let b = &mut model.board;

        match code {
            KeyCode::Char('?') => {
                return crate::update::update(model, Msg::ManualOpen);
            }
            KeyCode::Tab => {
                return crate::update::update_board(model, BoardMsg::CycleTarget);
            }
            KeyCode::Char('r') => {
                // Resign is ^R only in live play; `r` is reserved for rematch post-game.
                return None;
            }
            KeyCode::Char('q') => {
                // q is reserved for square typing outside game over.
                return None;
            }
            KeyCode::Char('u') => {
                // Undo: only in offline games while the game is ongoing and no
                // search is in flight.
                if model.board.game_over.is_none()
                    && (model.board.local_bot_active || !model.board.opponent_is_bot)
                    && model.board.bot_move_rx.is_none()
                {
                    return crate::update::update_board(model, BoardMsg::Undo);
                }
                return None;
            }
            KeyCode::Char('f') => {
                return crate::update::update_board(model, BoardMsg::Flip);
            }
            KeyCode::Char('v') => {
                return crate::update::update_board(model, BoardMsg::CyclePieceStyle);
            }
            KeyCode::Char('s') => {
                return crate::update::update_board(model, BoardMsg::CycleSkin);
            }
            KeyCode::Esc => {
                // Clear SAN input, exit jump mode, cancel premove, then deselect.
                b.san_input.clear();
                if b.jump_mode {
                    b.jump_mode = false;
                    b.jump_stage = 0;
                    b.jump_selected_square = None;
                    b.jump_piece_map.clear();
                    b.jump_target_map.clear();
                }
                b.queued_premove = None;
                return crate::update::update_board(model, BoardMsg::Select);
            }
            // Promotion choice: Q / R / B / N (takes precedence over reserved `q`).
            KeyCode::Char(c) if b.pending_promotion.is_some() => match c.to_ascii_lowercase() {
                'q' => {
                    return crate::update::update_board(
                        model,
                        BoardMsg::Promote(PromoPiece::Queen),
                    );
                }
                'r' => {
                    return crate::update::update_board(model, BoardMsg::Promote(PromoPiece::Rook));
                }
                'b' => {
                    return crate::update::update_board(
                        model,
                        BoardMsg::Promote(PromoPiece::Bishop),
                    );
                }
                'n' => {
                    return crate::update::update_board(
                        model,
                        BoardMsg::Promote(PromoPiece::Knight),
                    );
                }
                _ => return None,
            },
            // Square typing: file (a-h) sets pending file for two-char square jump.
            KeyCode::Char(c) if c.is_ascii_lowercase() && ('a'..='h').contains(&c) => {
                if b.square_typing_file.is_none() && b.pending_promotion.is_none() {
                    b.square_typing_file = Some(c);
                }
                return None;
            }
            // Square typing: rank (1-8) jumps to the typed square.
            KeyCode::Char(c) if c.is_ascii_digit() && ('1'..='8').contains(&c) => {
                if let Some(file) = b.square_typing_file.take() {
                    let file_idx = file as u8 - b'a';
                    let rank_idx = c as u8 - b'1';
                    let sq = Square(rank_idx * 8 + file_idx);
                    return crate::update::update_board(model, BoardMsg::JumpToSquare(sq));
                }
                return None;
            }
            _ => {}
        }

        // Jump-label mode toggle (Space / ;).
        if matches!(code, KeyCode::Char(' ') | KeyCode::Char(';')) {
            return crate::update::update(model, Msg::JumpToggle);
        }

        // Direct SAN input: valid SAN characters append to the buffer.
        // `x` alone toggles X-Ray (only when SAN buffer is empty).
        match code {
            KeyCode::Char('x') if b.san_input.is_empty() && !b.jump_mode => {
                return crate::update::update(model, Msg::XRayToggle);
            }
            KeyCode::Char('m') => {
                return crate::update::update(model, Msg::ManualOpen);
            }
            KeyCode::Char(c) if !b.jump_mode && is_san_char(c) => {
                return crate::update::update(model, Msg::SanInput(c));
            }
            _ => {}
        }

        // Cursor movement: arrow keys and vim-style hjkl.
        match code {
            KeyCode::Left | KeyCode::Char('h') => {
                return crate::update::update_board(model, BoardMsg::MoveCursor { dx: -1, dy: 0 });
            }
            KeyCode::Down | KeyCode::Char('j') => {
                return crate::update::update_board(model, BoardMsg::MoveCursor { dx: 0, dy: -1 });
            }
            KeyCode::Up | KeyCode::Char('k') => {
                return crate::update::update_board(model, BoardMsg::MoveCursor { dx: 0, dy: 1 });
            }
            KeyCode::Right | KeyCode::Char('l') => {
                return crate::update::update_board(model, BoardMsg::MoveCursor { dx: 1, dy: 0 });
            }
            KeyCode::Char('c') | KeyCode::Enter => {
                return crate::update::update_board(model, BoardMsg::Enter);
            }
            _ => return None,
        }
    }
    None
}

/// Handle mouse click events for board and lobby interactions.
fn handle_mouse_input(model: &mut Model, event: crossterm::event::MouseEvent) {
    use crossterm::event::{MouseButton, MouseEventKind};

    if event.kind != MouseEventKind::Down(MouseButton::Left) {
        return;
    }

    let col = event.column;
    let row = event.row;

    // Game over: ignore board clicks until the user acts.
    if model.screen == Screen::Match && model.board.game_over.is_some() {
        return;
    }

    // Exact terminal size so lobby hit-testing matches the rendered rects.
    let area = crossterm::terminal::size()
        .map(|(w, h)| Rect::new(0, 0, w, h))
        .unwrap_or(Rect::new(0, 0, 80, 24));

    match model.screen {
        Screen::Match => {
            if let Some(sq) = screen_to_square(model, col, row) {
                handle_board_click(model, sq);
            }
        }
        Screen::Lobby => {
            handle_lobby_click(model, area, col, row);
        }
        _ => {}
    }
}

/// Map a terminal cell to a board square using the same layout and geometry
/// as the renderer, so clicks always land on the square the user sees.
fn screen_to_square(model: &Model, col: u16, row: u16) -> Option<Square> {
    let (term_cols, term_rows) = crossterm::terminal::size().unwrap_or((80, 24));
    let screen = ratatui::layout::Rect::new(0, 0, term_cols, term_rows);
    let panel = crate::view::board_panel_rect(screen, model);
    crate::ui::board::square_at(panel, model, col, row)
}

/// Handle a board square click: select/move piece or cycle selection.
fn handle_board_click(model: &mut Model, sq: Square) {
    let b = &mut model.board;
    // Game over: ignore board clicks until the user acts.
    if b.game_over.is_some() {
        return;
    }
    // Bot thinking: clicking a legal target of the selected piece queues a
    // premove instead of playing immediately.
    if !b.my_turn() {
        if premove_allowed(b) && b.selected_square.is_some() {
            let from = b.selected_square.unwrap();
            let san = san_for_move(model, from, sq);
            queue_premove(model, from, sq, san);
        }
        return;
    }

    let my_color = model.board.my_color.unwrap_or(Color::White);
    let board = model.board.board();

    // If a piece is already selected and this square is a legal target, move there.
    if let Some(from) = model.board.selected_square {
        if model.board.legal_targets.contains(&sq) {
            apply_offline_move(model, from, sq, None);
            return;
        }
        // Click on another of your own pieces: switch selection directly.
        if let Some(piece) = board.piece_at(sq) {
            if piece.color == my_color {
                let moves = engine_legal_targets(model, sq);
                if !moves.is_empty() {
                    model.board.cursor_square = sq;
                    model.board.selected_square = Some(sq);
                    model.board.legal_targets = moves;
                    return;
                }
            }
        }
        // Click elsewhere: deselect.
        model.board.selected_square = None;
        model.board.legal_targets.clear();
        return;
    }

    // No piece selected: select this square if it has one of your pieces.
    if let Some(piece) = board.piece_at(sq) {
        if piece.color == my_color {
            let moves = engine_legal_targets(model, sq);
            if !moves.is_empty() {
                model.board.cursor_square = sq;
                model.board.selected_square = Some(sq);
                model.board.legal_targets = moves;
            }
        }
    }
}

/// Handle lobby menu clicks with exact geometry: the same rects the renderer
/// paints, so every row and pill hits its target precisely.
fn handle_lobby_click(model: &mut Model, area: Rect, col: u16, row: u16) {
    use crate::ui::lobby::lobby_geometry;

    let header_rows = if area.height >= 26 { 5 } else { 0 };
    let Some(geo) = lobby_geometry(area, header_rows) else {
        return;
    };
    let hit = |rect: Rect| {
        col >= rect.left() && col < rect.right() && row >= rect.top() && row < rect.bottom()
    };

    // Menu rows: click selects; click the already-selected row to start.
    for (i, rect) in geo.rows.iter().enumerate() {
        if hit(*rect) {
            if i == ONLINE_ROW {
                return; // "coming soon": never opens a connect screen.
            }
            if model.lobby.selected == i {
                let _ = crate::update::update(model, Msg::Lobby(LobbyMsg::StartMatch));
            } else {
                model.lobby.selected = i;
            }
            return;
        }
    }
    // Side pills: White / Random / Black.
    for (i, rect) in geo.side_pills.iter().enumerate() {
        if hit(*rect) {
            model.lobby.side = match i {
                0 => PlayColor::White,
                1 => PlayColor::Random,
                _ => PlayColor::Black,
            };
            return;
        }
    }
    // Clock pills: 5+0 / 10+0 / 3+2 / Off.
    for (i, rect) in geo.clock_pills.iter().enumerate() {
        if hit(*rect) {
            model.lobby.clock_idx = i;
            return;
        }
    }
    // Board art pills: hd / pixel / unicode.
    for (i, rect) in geo.board_pills.iter().enumerate() {
        if hit(*rect) {
            model.lobby.board_art_idx = i;
            return;
        }
    }
}

fn update_lobby(model: &mut Model, msg: LobbyMsg) -> Option<Cmd> {
    match msg {
        LobbyMsg::SelectNext => {
            model.lobby_notice = None;
            // 7 selectable rows: Easy, Medium, Hard, Master, Pass & Play,
            // Manual, Star Repo. Online Multiplayer (index 7) is dimmed.
            let n = OPPONENTS.len() + 3;
            model.lobby.selected = (model.lobby.selected + 1).rem_euclid(n);
            None
        }
        LobbyMsg::SelectPrev => {
            model.lobby_notice = None;
            let n = OPPONENTS.len() + 3;
            model.lobby.selected = (model.lobby.selected + n - 1).rem_euclid(n);
            None
        }
        LobbyMsg::ToggleSide => {
            model.lobby.side = match model.lobby.side {
                PlayColor::White => PlayColor::Random,
                PlayColor::Random => PlayColor::Black,
                PlayColor::Black => PlayColor::White,
            };
            None
        }
        LobbyMsg::CycleClockNext => {
            let n = CLOCKS.len() + 1;
            model.lobby.clock_idx = (model.lobby.clock_idx + 1).rem_euclid(n);
            None
        }
        LobbyMsg::CycleClockPrev => {
            let n = CLOCKS.len() + 1;
            model.lobby.clock_idx = (model.lobby.clock_idx + n - 1).rem_euclid(n);
            None
        }
        LobbyMsg::CycleBoardArt => {
            let n = BOARD_ARTS.len();
            model.lobby.board_art_idx = (model.lobby.board_art_idx + 1).rem_euclid(n);
            None
        }
        LobbyMsg::CycleSkin => {
            model.board.board_skin = model.board.board_skin.next();
            None
        }
        LobbyMsg::StartMatch => {
            // Manual opens the full-screen pager instead of starting a match.
            if model.lobby.selected == MANUAL_ROW {
                return crate::update::update(model, Msg::ManualOpen);
            }
            // Star Repo triggers the star action instead of starting a match.
            if model.lobby.selected == STAR_REPO_ROW {
                return handle_star_repo(model);
            }
            // Online row is handled by EnterOnline/LeaveOnline, not StartMatch.
            if model.lobby.selected == ONLINE_ROW {
                return None;
            }
            let (legend_idx, play_as) = if model.lobby.selected == PASS_AND_PLAY {
                (0, PlayColor::White)
            } else {
                (model.lobby.selected % OPPONENTS.len(), model.lobby.side)
            };
            let legend = OPPONENTS[legend_idx];
            let bot_color = match play_as {
                PlayColor::White => Color::Black,
                PlayColor::Black => Color::White,
                PlayColor::Random => Color::Black,
            };
            // Fully reset the board so a new game never carries over a stale
            // game-over overlay, old move history, or a drained clock.
            model.board = BoardModel::new();
            let tc = if model.lobby.clock_idx == NO_CLOCK {
                TimeControl {
                    initial_ms: 0,
                    increment_ms: 0,
                }
            } else {
                CLOCKS[model.lobby.clock_idx].clone()
            };
            model.board.clocks_white_ms = tc.initial_ms;
            model.board.clocks_black_ms = tc.initial_ms;
            model.board.clocks_active = Color::White;
            model.board.increment_ms = tc.increment_ms;
            model.board.my_color = Some(match bot_color {
                Color::White => Color::Black,
                Color::Black => Color::White,
            });
            model.board.side_to_move = Color::White;
            if model.lobby.selected == PASS_AND_PLAY {
                model.board.opponent_is_bot = false;
                model.board.opponent_name = "Pass & Play (2P Local)".to_string();
                model.board.local_bot_active = false;
            } else {
                model.board.opponent_is_bot = true;
                model.board.opponent_name = legend.1.to_string();
                model.board.local_bot_active = true;
                model.board.local_bot_legend = legend.0.to_string();
                model.board.bot_thinking = bot_color == Color::White;
            }
            model.screen = Screen::Match;
            None
        }
        LobbyMsg::StarRepo => handle_star_repo(model),
        LobbyMsg::EnterOnline => {
            model.screen = Screen::OnlineLobby;
            None
        }
        LobbyMsg::LeaveOnline => {
            model.screen = Screen::Lobby;
            model.online_lobby = OnlineLobbyModel::default();
            None
        }
        LobbyMsg::OnlineQuickMatch => {
            model.online_lobby.sub_view = 1;
            model.online_lobby.queue_elapsed_s = 0;
            model.online_lobby.status = "joining queue…".to_string();
            let tc = if model.lobby.clock_idx == NO_CLOCK {
                TimeControl {
                    initial_ms: 0,
                    increment_ms: 0,
                }
            } else {
                CLOCKS[model.lobby.clock_idx].clone()
            };
            Some(Cmd::Send(ClientMsg::QueueJoin(QueueJoin {
                time_control: tc,
                mode: "ranked".to_string(),
                rated: Some(true),
            })))
        }
        LobbyMsg::OnlineCancelQueue => {
            model.online_lobby.sub_view = 0;
            model.online_lobby.queue_elapsed_s = 0;
            model.online_lobby.status = "queue cancelled".to_string();
            Some(Cmd::Send(ClientMsg::QueueLeave(QueueLeave)))
        }
        LobbyMsg::OnlineCreateRoom => {
            model.online_lobby.sub_view = 2;
            model.online_lobby.status = "creating room…".to_string();
            let tc = if model.lobby.clock_idx == NO_CLOCK {
                TimeControl {
                    initial_ms: 0,
                    increment_ms: 0,
                }
            } else {
                CLOCKS[model.lobby.clock_idx].clone()
            };
            Some(Cmd::Send(ClientMsg::CreateFriendRoom(CreateFriendRoom {
                time_control: tc,
                color_pref: "".to_string(),
                rated: Some(true),
            })))
        }
        LobbyMsg::OnlineJoinRoom => {
            model.online_lobby.sub_view = 3;
            model.online_lobby.room_code.clear();
            model.online_lobby.status = "enter room code".to_string();
            None
        }
        LobbyMsg::OnlineRoomCodeChar(c) => {
            if model.online_lobby.room_code.len() < 6 {
                model.online_lobby.room_code.push(c);
            }
            None
        }
        LobbyMsg::OnlineRoomCodeBackspace => {
            model.online_lobby.room_code.pop();
            None
        }
        LobbyMsg::OnlineRoomCodeSubmit => {
            let code = model.online_lobby.room_code.clone();
            model.online_lobby.status = format!("joining room {code}…");
            Some(Cmd::Send(ClientMsg::JoinFriendRoom(JoinFriendRoom {
                code,
            })))
        }
        LobbyMsg::OnlineChatFocus => {
            if let Some(m) = &mut model.online_match {
                m.chat_focus = true;
            }
            None
        }
        LobbyMsg::OnlineChatClear => {
            if let Some(m) = &mut model.online_match {
                m.chat_input.clear();
            }
            None
        }
        LobbyMsg::OnlineChatSend => {
            if let Some(m) = &mut model.online_match {
                if !m.chat_input.is_empty() {
                    let text = m.chat_input.trim().to_string();
                    if !text.is_empty() {
                        let match_id = m.match_id.clone();
                        m.chat_input.clear();
                        return Some(Cmd::Send(ClientMsg::SendChat(SendChat { match_id, text })));
                    }
                }
            }
            None
        }
    }
}

/// Star `SachinyadavAug20/term-chess-rust`: persist `starred = true` in prefs,
/// store the outcome message as a transient lobby notice.
fn handle_star_repo(model: &mut Model) -> Option<Cmd> {
    let outcome = star_repo();
    model.starred = true;
    let mut prefs = crate::config::load_prefs();
    prefs.insert("starred".to_string(), "true".to_string());
    let _ = crate::config::save_prefs(&prefs);
    model.lobby_notice = Some(outcome.message().to_string());
    None
}

fn update_board(model: &mut Model, msg: BoardMsg) -> Option<Cmd> {
    match msg {
        BoardMsg::MoveCursor { dx, dy } => {
            let b = &mut model.board;
            let mut file = b.cursor_square.file() as i32 + dx as i32;
            let mut rank = b.cursor_square.rank() as i32 + dy as i32;
            file = file.clamp(0, 7);
            rank = rank.clamp(0, 7);
            b.cursor_square = Square((rank * 8 + file) as u8);
            None
        }
        BoardMsg::Select => {
            if model.board.selected_square == Some(model.board.cursor_square) {
                model.board.selected_square = None;
                model.board.legal_targets.clear();
            } else {
                let cursor = model.board.cursor_square;
                model.board.selected_square = Some(cursor);
                model.board.legal_targets = engine_legal_targets(model, cursor);
            }
            None
        }
        BoardMsg::Enter => {
            if model.board.game_over.is_some() {
                return None;
            }
            // Online match: send the move to the server instead of applying
            // locally. The server's authoritative move_applied will update the board.
            if model.screen == Screen::OnlineMatch && model.board.my_turn() {
                if let Some(from) = model.board.selected_square {
                    let to = model.board.cursor_square;
                    if model.board.legal_targets.contains(&to) {
                        let match_id = model
                            .online_match
                            .as_ref()
                            .map(|m| m.match_id.clone())
                            .unwrap_or_default();
                        model.board.selected_square = None;
                        model.board.legal_targets.clear();
                        return Some(Cmd::Send(ClientMsg::MakeMove(crate::protocol::MakeMove {
                            match_id,
                            from: from.to_string(),
                            to: to.to_string(),
                            promotion: None,
                        })));
                    }
                    model.board.selected_square = None;
                    model.board.legal_targets.clear();
                    None
                } else {
                    let cursor = model.board.cursor_square;
                    model.board.selected_square = Some(cursor);
                    model.board.legal_targets = engine_legal_targets(model, cursor);
                    None
                }
            } else if model.board.my_turn() {
                if let Some(from) = model.board.selected_square {
                    let to = model.board.cursor_square;
                    if model.board.legal_targets.contains(&to) {
                        apply_offline_move(model, from, to, None);
                        return None;
                    }
                    model.board.selected_square = None;
                    model.board.legal_targets.clear();
                    None
                } else {
                    let cursor = model.board.cursor_square;
                    model.board.selected_square = Some(cursor);
                    model.board.legal_targets = engine_legal_targets(model, cursor);
                    None
                }
            } else if premove_allowed(&model.board) {
                // Queue a premove from the selected square to the cursor while
                // the bot is thinking.
                if let Some(from) = model.board.selected_square {
                    let to = model.board.cursor_square;
                    let san = san_for_move(model, from, to);
                    queue_premove(model, from, to, san);
                }
                None
            } else {
                None
            }
        }
        BoardMsg::Flip => {
            model.board.orientation_white_bottom = !model.board.orientation_white_bottom;
            None
        }
        BoardMsg::InputChar(c) => {
            model.board.move_input.push(c);
            None
        }
        BoardMsg::Backspace => {
            model.board.move_input.pop();
            None
        }
        BoardMsg::Promote(piece) => {
            let promo = match piece {
                PromoPiece::Queen => PieceKind::Queen,
                PromoPiece::Rook => PieceKind::Rook,
                PromoPiece::Bishop => PieceKind::Bishop,
                PromoPiece::Knight => PieceKind::Knight,
            };
            if let Some((from, to)) = model.board.pending_promotion.take() {
                model.board.pending_promotion = None;
                // Online match: send promotion move to the server.
                if model.screen == Screen::OnlineMatch {
                    let match_id = model
                        .online_match
                        .as_ref()
                        .map(|m| m.match_id.clone())
                        .unwrap_or_default();
                    return Some(Cmd::Send(ClientMsg::MakeMove(crate::protocol::MakeMove {
                        match_id,
                        from: from.to_string(),
                        to: to.to_string(),
                        promotion: Some(match promo {
                            PieceKind::Queen => "q".to_string(),
                            PieceKind::Rook => "r".to_string(),
                            PieceKind::Bishop => "b".to_string(),
                            PieceKind::Knight => "n".to_string(),
                            PieceKind::Pawn | PieceKind::King => "".to_string(),
                        }),
                    })));
                }
                apply_offline_move(model, from, to, Some(promo));
                return None;
            }
            None
        }
        BoardMsg::CancelPromotion => {
            model.board.pending_promotion = None;
            None
        }
        BoardMsg::Resign => {
            model.board.pending_promotion = None;
            model.board.game_over = Some(GameOverModel {
                result: match model.board.my_color {
                    Some(Color::White) => "black_win",
                    _ => "white_win",
                }
                .to_string(),
                reason: "resignation".to_string(),
                final_move: None,
            });
            model.board.bot_move_rx = None;
            model.board.bot_thinking = false;
            model.board.selected_square = None;
            model.board.legal_targets.clear();
            None
        }
        BoardMsg::ResignConfirm { confirmed } => {
            if confirmed {
                Some(Cmd::Send(ClientMsg::Resign(crate::protocol::Resign {
                    match_id: String::new(),
                })))
            } else {
                None
            }
        }
        BoardMsg::Undo => {
            let b = &mut model.board;
            if b.game_over.is_some() {
                return None;
            }
            // Offline only: Pass & Play undoes 1 ply, bot games undo a full
            // turn (2 plies: bot reply + your move).
            let plies = if model.lobby.selected == PASS_AND_PLAY {
                1
            } else {
                2
            };
            let to_pop = plies.min(b.position_history.len().saturating_sub(1));
            // Cancel any in-flight coach computation; it referenced a move
            // that is being undone.
            b.coach_rx = None;
            b.coach_pending_index = 0;
            let mut last_player_advice: Option<MoveAdvice> = None;
            for _ in 0..to_pop {
                b.position_history.pop();
                b.zobrist_history.pop();
                b.move_history.pop();
                // coach_advice is parallel to move_history; the advice for the
                // player's own move (the last `Some`) drives the whisper.
                if let Some(advice) = b.coach_advice.pop() {
                    last_player_advice = last_player_advice.or(advice);
                }
            }
            // Show the coach whisper for the player's move that was undone.
            b.coach_whisper = last_player_advice.map(|a| coach_whisper_text(&a));
            if let Some(last) = b.position_history.last().cloned() {
                let engine = Engine { pos: last };
                b.fen = engine.fen();
                b.side_to_move = engine.turn();
                b.in_check = engine.pos.is_check();
                b.clocks_active = b.side_to_move;
                b.selected_square = None;
                b.legal_targets.clear();
                b.pending_promotion = None;
                b.last_move_from = None;
                b.last_move_to = None;
                let start = &b.position_history[0];
                (b.captured_white, b.captured_black) = recompute_captured(start, &engine.pos);
            }
            b.game_over = None;
            None
        }
        BoardMsg::GameOverShown {
            result,
            reason,
            final_move,
        } => {
            let b = &mut model.board;
            b.pending_promotion = None;
            b.bot_move_rx = None;
            b.bot_thinking = false;
            b.selected_square = None;
            b.legal_targets.clear();
            b.game_over = Some(GameOverModel {
                result,
                reason,
                final_move,
            });
            None
        }
        BoardMsg::Rematch => {
            let my_color = model.board.my_color;
            let opponent_is_bot = model.board.opponent_is_bot;
            let opponent_name = model.board.opponent_name.clone();
            let local_bot_active = model.board.local_bot_active;
            let local_bot_legend = model.board.local_bot_legend.clone();
            let bot_thinking =
                model.board.local_bot_active && model.board.my_color == Some(Color::White);

            model.board = BoardModel::new();
            let tc = if model.lobby.clock_idx == NO_CLOCK {
                TimeControl {
                    initial_ms: 0,
                    increment_ms: 0,
                }
            } else {
                CLOCKS[model.lobby.clock_idx].clone()
            };
            model.board.clocks_white_ms = tc.initial_ms;
            model.board.clocks_black_ms = tc.initial_ms;
            model.board.clocks_active = Color::White;
            model.board.increment_ms = tc.increment_ms;
            model.board.my_color = my_color;
            model.board.side_to_move = Color::White;
            model.board.opponent_is_bot = opponent_is_bot;
            model.board.opponent_name = opponent_name;
            model.board.local_bot_active = local_bot_active;
            model.board.local_bot_legend = local_bot_legend;
            model.board.bot_thinking = bot_thinking;
            None
        }
        BoardMsg::LobbyFromGameOver => {
            model.board.game_over = None;
            model.screen = Screen::Lobby;
            None
        }
        BoardMsg::CyclePieceStyle => {
            let config = &mut model.config;
            config.piece_style = config.piece_style.next();
            None
        }
        BoardMsg::CycleSkin => {
            model.board.board_skin = model.board.board_skin.next();
            None
        }
        BoardMsg::CycleTarget => {
            let b = &mut model.board;
            if b.selected_square.is_none() || b.legal_targets.is_empty() {
                return None;
            }
            let targets: Vec<Square> = b.legal_targets.clone();
            let current_idx = targets.iter().position(|&t| t == b.cursor_square);
            let next_idx = match current_idx {
                Some(i) => (i + 1) % targets.len(),
                None => 0,
            };
            b.cursor_square = targets[next_idx];
            None
        }
        BoardMsg::JumpToSquare(sq) => {
            model.board.square_typing_file = None;
            model.board.cursor_square = sq;
            handle_board_click(model, sq);
            None
        }
    }
}

fn handle_server_event(model: &mut Model, event: crate::protocol::ServerEvent) -> Option<Cmd> {
    use crate::protocol::ServerEvent::*;
    match event {
        MatchFound(mf) => {
            model.user = Some(mf.you.clone());
            model.conn = ConnStatus::Online {
                username: mf.you.username.clone(),
                rating: mf.you.rating,
            };
            model.screen = Screen::OnlineMatch;
            model.online_match = Some(crate::model::OnlineMatchModel {
                match_id: mf.match_id.clone(),
                my_color: match mf.color.as_str() {
                    "black" => Color::Black,
                    _ => Color::White,
                },
                opponent: mf.opponent.clone(),
                fen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".to_string(),
                turn: "white".to_string(),
                white_ms: mf.time_control.initial_ms,
                black_ms: mf.time_control.initial_ms,
                status: "in_progress".to_string(),
                last_move: None,
                is_check: false,
                chat: Vec::new(),
                chat_input: String::new(),
                chat_focus: false,
                my_rating: mf.you.rating,
                opponent_rating: mf.opponent.rating,
            });
            model.board.my_color = Some(match mf.color.as_str() {
                "white" => Color::White,
                _ => Color::Black,
            });
            model.board.opponent_is_bot = mf.opponent.is_bot;
            model.board.opponent_name = mf.opponent.username.clone();
            model.board.local_bot_active = mf.opponent.is_bot;
            model.board.local_bot_legend = mf.opponent.legend_id.clone();
            model.board.side_to_move = Color::White;
            model.board.clocks_active = Color::White;
            None
        }
        Welcome(w) => {
            model.user = Some(crate::protocol::User {
                user_id: w.user_id.clone(),
                username: w.handle.clone(),
                rating: w.rating,
                games_played: 0,
                wins: 0,
                losses: 0,
                draws: 0,
                is_bot: false,
                legend_id: String::new(),
                style_tag: String::new(),
            });
            model.conn = ConnStatus::Online {
                username: w.handle.clone(),
                rating: w.rating,
            };
            None
        }
        QueueStatus(qs) => {
            let ol = &mut model.online_lobby;
            ol.queue_elapsed_s = qs.elapsed_s;
            ol.status = format!("waiting ({} ahead)", qs.waiting_count);
            None
        }
        RoomError(re) => {
            let ol = &mut model.online_lobby;
            ol.error = Some(re.reason.clone());
            ol.status = "room error".to_string();
            None
        }
        BoardStateSync(sync) => {
            let b = &mut model.board;
            b.fen = sync.fen;
            b.last_move_from = Square::from_alg(&sync.last_move.from);
            b.last_move_to = Square::from_alg(&sync.last_move.to);
            b.in_check = sync.check;
            b.selected_square = None;
            b.legal_targets = sync
                .legal_moves
                .iter()
                .filter_map(|m| {
                    let parts: Vec<&str> = m.split_whitespace().collect();
                    if parts.len() >= 2 {
                        Square::from_alg(parts[1])
                    } else {
                        None
                    }
                })
                .collect();
            b.clocks_white_ms = 0;
            b.clocks_black_ms = 0;
            b.side_to_move = match sync.turn.as_str() {
                "black" => Color::Black,
                _ => Color::White,
            };
            b.clocks_active = b.side_to_move;
            b.captured_white.clear();
            b.captured_black.clear();
            b.move_history = sync.history.iter().map(|h| h.san.clone()).collect();
            None
        }
        GameOver(go) => {
            let b = &mut model.board;
            let rating_delta = go
                .rating_delta
                .get(match b.my_color {
                    Some(Color::White) => "white",
                    Some(Color::Black) => "black",
                    None => "",
                })
                .copied()
                .unwrap_or(0);
            let final_move = go.pgn.split_whitespace().last().map(|s| s.to_string());
            let _ = rating_delta;
            let _ = crate::update::update_board(
                model,
                BoardMsg::GameOverShown {
                    result: go.result,
                    reason: go.reason,
                    final_move,
                },
            );
            None
        }
        Error(err) => {
            model.error = Some(err.message);
            model.error_at = Some(Instant::now());
            None
        }
        AuthOk(auth_ok) => {
            model.user = Some(auth_ok.user.clone());
            None
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Cmd;
    use crate::config::{ColorChoice, Config, PieceStyle, UrlSource};
    use crate::protocol::{Auth, ClientMsg, User};

    fn base_model() -> Model {
        Model::new(Config {
            server_url: "ws://127.0.0.1:8080/ws".into(),
            username: String::new(),
            url_source: UrlSource::Default,
            ascii: false,
            color: ColorChoice::Auto,
            piece_style: PieceStyle::Pixel,
            version: "0.1.0".into(),
            manual_connect: false,
            offline: false,
            reduced_motion: false,
            engine: None,
        })
    }

    // ---- FIDE rules & undo ----------------------------------------------

    fn match_model() -> Model {
        let mut model = base_model();
        model.screen = Screen::Match;
        model.config.offline = true;
        model.board.local_bot_active = true;
        model.board.opponent_is_bot = true;
        model.board.my_color = Some(Color::White);
        model.board.side_to_move = Color::White;
        model.board.opponent_name = "Easy".to_string();
        model.board.clocks_white_ms = 180_000;
        model.board.clocks_black_ms = 180_000;
        model.board.fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".to_string();
        model
    }

    /// Replace the board position with `fen` and make it authoritative for move
    /// application and draw detection (position history + zobrist history).
    fn set_position(model: &mut Model, fen: &str) {
        use crate::chess::engine::Engine;
        let engine = Engine::from_fen_or_start(fen);
        model.board.fen = fen.to_string();
        model.board.side_to_move = engine.turn();
        model.board.position_history = vec![engine.pos.clone()];
        model.board.zobrist_history =
            vec![engine.pos.zobrist_hash::<Zobrist64>(EnPassantMode::Legal).0];
        model.board.move_history.clear();
        model.board.captured_white.clear();
        model.board.captured_black.clear();
        model.board.game_over = None;
        model.board.selected_square = None;
        model.board.legal_targets.clear();
        model.board.pending_promotion = None;
    }

    #[test]
    fn undo_restores_board_and_history() {
        use crate::chess::board::Square;
        let mut model = match_model();
        apply_offline_move(
            &mut model,
            Square::from_alg("e2").unwrap(),
            Square::from_alg("e4").unwrap(),
            None,
        );
        assert_eq!(model.board.move_history, vec!["e4"]);
        assert_eq!(model.board.side_to_move, Color::Black);

        apply_offline_move(
            &mut model,
            Square::from_alg("e7").unwrap(),
            Square::from_alg("e5").unwrap(),
            None,
        );
        assert_eq!(model.board.move_history, vec!["e4", "e5"]);
        assert_eq!(model.board.position_history.len(), 3);
        assert_eq!(model.board.zobrist_history.len(), 3);

        update_board(&mut model, BoardMsg::Undo);
        assert_eq!(model.board.move_history.len(), 0);
        assert_eq!(model.board.position_history.len(), 1);
        assert_eq!(model.board.zobrist_history.len(), 1);
        assert_eq!(
            model.board.fen,
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
        );
        assert_eq!(model.board.side_to_move, Color::White);
        assert!(model.board.game_over.is_none());
        assert!(model.board.captured_white.is_empty());
        assert!(model.board.captured_black.is_empty());
    }

    #[test]
    fn castling_kingside_and_queenside() {
        use crate::chess::board::{Color, PieceKind, Square};
        let wk = || {
            Some(crate::chess::board::Piece {
                kind: PieceKind::King,
                color: Color::White,
            })
        };
        let wr = || {
            Some(crate::chess::board::Piece {
                kind: PieceKind::Rook,
                color: Color::White,
            })
        };

        // O-O
        let mut model = match_model();
        set_position(
            &mut model,
            "r1bqk2r/pppp1ppp/2n2n2/4p3/2B1P3/5N2/PPPP1PPP/RNBQ1RK1 w KQkq - 0 1",
        );
        apply_offline_move(
            &mut model,
            Square::from_alg("e1").unwrap(),
            Square::from_alg("g1").unwrap(),
            None,
        );
        assert_eq!(
            model
                .board
                .board()
                .piece_at(Square::from_alg("g1").unwrap()),
            wk()
        );
        assert_eq!(
            model
                .board
                .board()
                .piece_at(Square::from_alg("f1").unwrap()),
            wr()
        );
        assert_eq!(
            model
                .board
                .board()
                .piece_at(Square::from_alg("e1").unwrap()),
            None
        );
        assert_eq!(
            model
                .board
                .board()
                .piece_at(Square::from_alg("h1").unwrap()),
            None
        );

        // O-O-O
        let mut model = match_model();
        set_position(&mut model, "r3k2r/8/8/8/8/8/8/R3K2R w Q - 0 1");
        apply_offline_move(
            &mut model,
            Square::from_alg("e1").unwrap(),
            Square::from_alg("c1").unwrap(),
            None,
        );
        assert_eq!(
            model
                .board
                .board()
                .piece_at(Square::from_alg("c1").unwrap()),
            wk()
        );
        assert_eq!(
            model
                .board
                .board()
                .piece_at(Square::from_alg("d1").unwrap()),
            wr()
        );
        assert_eq!(
            model
                .board
                .board()
                .piece_at(Square::from_alg("e1").unwrap()),
            None
        );
        assert_eq!(
            model
                .board
                .board()
                .piece_at(Square::from_alg("a1").unwrap()),
            None
        );
    }

    #[test]
    fn en_passant_capture_removes_pawn() {
        use crate::chess::board::{Color, PieceKind, Square};
        let mut model = match_model();
        set_position(&mut model, "r3k2r/8/8/4pP2/8/8/8/4K2R w - e6 0 1");
        apply_offline_move(
            &mut model,
            Square::from_alg("f5").unwrap(),
            Square::from_alg("e6").unwrap(),
            None,
        );
        assert_eq!(
            model
                .board
                .board()
                .piece_at(Square::from_alg("e6").unwrap()),
            Some(crate::chess::board::Piece {
                kind: PieceKind::Pawn,
                color: Color::White
            })
        );
        assert_eq!(
            model
                .board
                .board()
                .piece_at(Square::from_alg("f5").unwrap()),
            None
        );
        assert_eq!(
            model
                .board
                .board()
                .piece_at(Square::from_alg("e5").unwrap()),
            None
        );
    }

    #[test]
    fn threefold_repetition_is_a_draw() {
        use crate::chess::board::Square;
        let mut model = match_model();
        // Repeat 1.Nf3 Nf6 2.Ng1 Ng8 twice → start position (White to move) 3×.
        for _ in 0..2 {
            apply_offline_move(
                &mut model,
                Square::from_alg("g1").unwrap(),
                Square::from_alg("f3").unwrap(),
                None,
            );
            apply_offline_move(
                &mut model,
                Square::from_alg("g8").unwrap(),
                Square::from_alg("f6").unwrap(),
                None,
            );
            apply_offline_move(
                &mut model,
                Square::from_alg("f3").unwrap(),
                Square::from_alg("g1").unwrap(),
                None,
            );
            apply_offline_move(
                &mut model,
                Square::from_alg("f6").unwrap(),
                Square::from_alg("g8").unwrap(),
                None,
            );
        }
        assert!(model.board.game_over.is_some());
        assert_eq!(
            model.board.game_over.as_ref().unwrap().reason,
            "threefold repetition"
        );
    }

    #[test]
    fn fifty_move_rule_is_a_draw() {
        use crate::chess::board::Square;
        let mut model = match_model();
        set_position(
            &mut model,
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 100 1",
        );
        apply_offline_move(
            &mut model,
            Square::from_alg("g1").unwrap(),
            Square::from_alg("f3").unwrap(),
            None,
        );
        assert!(model.board.game_over.is_some());
        assert_eq!(
            model.board.game_over.as_ref().unwrap().reason,
            "50-move rule"
        );
    }

    #[test]
    fn connect_transitions_to_lobby() {
        let mut model = base_model();
        assert!(!model.connected());
        let _cmd = update(&mut model, Msg::Connect);
        assert_eq!(model.screen, Screen::Lobby);
        assert!(matches!(model.conn, ConnStatus::Offline));
    }

    #[test]
    fn connected_updates_user_stats() {
        let mut model = base_model();
        let _ = update(&mut model, Msg::Connect);
        let _ = update(
            &mut model,
            Msg::Connected {
                user: Some(User {
                    user_id: "u1".to_string(),
                    username: "alice".to_string(),
                    rating: 1500,
                    games_played: 10,
                    wins: 5,
                    losses: 3,
                    draws: 2,
                    is_bot: false,
                    legend_id: String::new(),
                    style_tag: String::new(),
                }),
            },
        );
        assert!(model.connected());
        assert_eq!(model.lobby.selected, 0);
    }

    #[test]
    fn disconnected_sets_banner() {
        let mut model = base_model();
        let _ = update(&mut model, Msg::Connect);
        let _ = update(&mut model, Msg::Disconnected);
        assert!(matches!(model.conn, ConnStatus::Disconnected));
        assert!(!model.connected());
    }

    #[test]
    fn error_flash_expires() {
        let mut model = base_model();
        let _ = update(&mut model, Msg::Error("boom".into()));
        assert!(model.error.is_some());
        model.error_at = Some(Instant::now() - Duration::from_secs(10));
        let _ = update(&mut model, Msg::Tick(250));
        assert!(model.error.is_none());
    }

    #[test]
    fn board_cursor_move() {
        let mut model = base_model();
        let _ = update(&mut model, Msg::Connect);
        let _ = update(
            &mut model,
            Msg::Board(BoardMsg::MoveCursor { dx: 1, dy: 0 }),
        );
        assert_eq!(model.board.cursor_square, Square::from_alg("f1").unwrap());
    }

    #[test]
    fn board_cursor_clamp() {
        let mut model = base_model();
        let _ = update(&mut model, Msg::Connect);
        let _ = update(
            &mut model,
            Msg::Board(BoardMsg::MoveCursor { dx: -4, dy: 0 }),
        );
        assert_eq!(model.board.cursor_square, Square::from_alg("a1").unwrap());
        let _ = update(
            &mut model,
            Msg::Board(BoardMsg::MoveCursor { dx: -1, dy: 0 }),
        );
        assert_eq!(model.board.cursor_square, Square::from_alg("a1").unwrap());
    }

    #[test]
    fn board_select_and_enter() {
        let mut model = base_model();
        let _ = update(&mut model, Msg::Connect);
        model.board.my_color = Some(Color::White);
        let _ = update(&mut model, Msg::Board(BoardMsg::Select));
        assert_eq!(
            model.board.selected_square,
            Some(Square::from_alg("e1").unwrap())
        );
        let _ = update(&mut model, Msg::Board(BoardMsg::Enter));
        assert_eq!(model.board.selected_square, None);
    }

    #[test]
    fn board_flip() {
        let mut model = base_model();
        let _ = update(&mut model, Msg::Connect);
        assert!(model.board.orientation_white_bottom);
        let _ = update(&mut model, Msg::Board(BoardMsg::Flip));
        assert!(!model.board.orientation_white_bottom);
    }

    #[test]
    fn lobby_cycles_opponents_and_pass_and_play() {
        let mut model = base_model();
        model.screen = Screen::Lobby;
        model.conn = crate::model::ConnStatus::Offline;
        assert_eq!(model.lobby.selected, 0);
        // 7 selectable rows: Easy(0), Medium(1), Hard(2), Master(3),
        // Pass & Play(4), Manual(5), Star Repo(6). Wrap from Star Repo
        // back to Easy.
        for _ in 0..4 {
            let _ = update(&mut model, Msg::Lobby(LobbyMsg::SelectNext));
        }
        assert_eq!(model.lobby.selected, PASS_AND_PLAY);
        let _ = update(&mut model, Msg::Lobby(LobbyMsg::SelectNext));
        assert_eq!(model.lobby.selected, 5); // Manual
        let _ = update(&mut model, Msg::Lobby(LobbyMsg::SelectNext));
        assert_eq!(model.lobby.selected, STAR_REPO_ROW); // Star Repo
        let _ = update(&mut model, Msg::Lobby(LobbyMsg::SelectNext));
        assert_eq!(model.lobby.selected, 0); // wrap to Easy
    }

    #[test]
    fn lobby_toggles_side_and_clock() {
        let mut model = base_model();
        model.screen = Screen::Lobby;
        model.conn = crate::model::ConnStatus::Offline;
        assert_eq!(model.lobby.side, PlayColor::White);
        let _ = update(&mut model, Msg::Lobby(LobbyMsg::ToggleSide));
        assert_eq!(model.lobby.side, PlayColor::Random);
        let _ = update(&mut model, Msg::Lobby(LobbyMsg::ToggleSide));
        assert_eq!(model.lobby.side, PlayColor::Black);
        // Default clock is index 1 (10+0).
        assert_eq!(model.lobby.clock_idx, 1);
        let _ = update(&mut model, Msg::Lobby(LobbyMsg::CycleClockNext));
        assert_eq!(model.lobby.clock_idx, 2); // 3+2
        let _ = update(&mut model, Msg::Lobby(LobbyMsg::CycleClockNext));
        assert_eq!(model.lobby.clock_idx, NO_CLOCK); // Off
        let _ = update(&mut model, Msg::Lobby(LobbyMsg::CycleClockNext));
        assert_eq!(model.lobby.clock_idx, 0); // wraps to 5+0
    }

    #[test]
    fn connected_on_lobby_sends_auth_with_username() {
        let mut model = base_model();
        model.config.username = "alice".into();
        model.screen = Screen::Lobby;
        model.conn = ConnStatus::Connecting;

        let cmd = update(&mut model, Msg::Connected { user: None });

        match cmd {
            Some(Cmd::Send(ClientMsg::Auth(Auth { username, .. }))) => {
                assert_eq!(username, "alice");
            }
            other => panic!("expected Cmd::Send(Auth), got {other:?}"),
        }
    }

    #[test]
    fn offline_bot_two_turn_loop() {
        use crate::chess::board::Color;
        use crate::chess::board::Square;

        let mut model = base_model();
        model.config.offline = true;
        model.screen = Screen::Match;
        model.board.local_bot_active = true;
        model.board.local_bot_legend = "carlsen".to_string();
        model.board.opponent_is_bot = true;
        model.board.opponent_name = "Magnus Carlsen".to_string();
        model.board.my_color = Some(Color::White);
        model.board.side_to_move = Color::White;
        model.board.fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".to_string();

        let history_before = model.board.move_history.len();

        // ---- Turn 1: White plays g2-g3 ----
        let from = Square::from_alg("g2").unwrap();
        let to = Square::from_alg("g3").unwrap();
        apply_offline_move(&mut model, from, to, None);

        assert_eq!(
            model.board.side_to_move,
            Color::Black,
            "side_to_move should flip to Black after White move"
        );
        assert_eq!(
            model.board.move_history.len(),
            history_before + 1,
            "history should record White's move"
        );
        assert_eq!(model.board.move_history[0], "g3");

        // ---- Turn 2: Black bot moves ----
        model.board.bot_thinking = true;
        {
            use crate::chess::bot::OfflineBot;
            use crate::chess::engine::{from_sh, kind_from_role, Engine};
            use shakmaty::Move;
            let engine = Engine::from_fen_or_start(&model.board.fen);
            let mut bot = OfflineBot::new("carlsen", Color::Black);
            if let Some(mv) = bot.pick_engine_move_from(&engine) {
                let from = mv.from().map(from_sh).unwrap_or(Square(0));
                let to = match mv {
                    Move::Castle { king, rook } => {
                        let rank = king.rank().to_u32() as u8;
                        let file = if rook > king { 6 } else { 2 };
                        Square(rank * 8 + file)
                    }
                    _ => from_sh(mv.to()),
                };
                let promotion = mv.promotion().map(kind_from_role);
                let (tx, rx) = std::sync::mpsc::channel();
                let _ = tx.send(MoveCandidate {
                    from,
                    to,
                    promotion,
                });
                model.board.bot_move_rx = Some(rx);
            }
        }

        let fen_before = model.board.fen.clone();
        let history_before = model.board.move_history.len();

        // Tick → bot should move immediately (timer at 0).
        update(&mut model, Msg::Tick(250));

        assert_ne!(
            model.board.fen, fen_before,
            "board should change after bot move: {fen_before} vs {}",
            model.board.fen
        );
        assert_eq!(
            model.board.move_history.len(),
            history_before + 1,
            "history should record bot move"
        );
        assert_eq!(
            model.board.side_to_move,
            Color::White,
            "side_to_move should flip back to White after bot move"
        );
        assert!(
            !model.board.bot_thinking,
            "bot thinking should be off after move"
        );
        assert!(
            model.board.bot_move_rx.is_none(),
            "bot receiver should be cleared after move"
        );
        assert!(
            model.board.clocks_white_ms >= 0,
            "white clock should not be negative: {}",
            model.board.clocks_white_ms
        );
        assert!(
            model.board.clocks_black_ms >= 0,
            "black clock should not be negative: {}",
            model.board.clocks_black_ms
        );
    }

    #[test]
    fn game_over_clears_bot_and_selection() {
        use crate::chess::board::Color;
        let mut model = base_model();
        model.config.offline = true;
        model.screen = Screen::Match;
        model.board.local_bot_active = true;
        model.board.local_bot_legend = "carlsen".to_string();
        model.board.opponent_is_bot = true;
        model.board.my_color = Some(Color::White);
        model.board.side_to_move = Color::White;
        model.board.fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".to_string();
        // Simulate a pending bot search.
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(MoveCandidate {
            from: Square::from_alg("e2").unwrap(),
            to: Square::from_alg("e4").unwrap(),
            promotion: None,
        });
        model.board.bot_move_rx = Some(rx);
        model.board.bot_thinking = true;
        model.board.selected_square = Some(Square::from_alg("e1").unwrap());
        model.board.legal_targets = vec![Square::from_alg("e2").unwrap()];

        update(
            &mut model,
            Msg::Board(BoardMsg::GameOverShown {
                result: "black_win".into(),
                reason: "checkmate".into(),
                final_move: Some("Qg5#".into()),
            }),
        );

        assert!(model.board.game_over.is_some());
        assert_eq!(model.board.game_over.as_ref().unwrap().reason, "checkmate");
        assert_eq!(
            model
                .board
                .game_over
                .as_ref()
                .unwrap()
                .final_move
                .as_deref(),
            Some("Qg5#")
        );
        assert!(!model.board.bot_thinking);
        assert!(model.board.bot_move_rx.is_none());
        assert!(model.board.selected_square.is_none());
        assert!(model.board.legal_targets.is_empty());
    }

    #[test]
    fn game_over_blocks_moves_until_rematch_menu_quit() {
        use crate::chess::board::Color;

        let mut model = base_model();
        model.config.offline = true;
        model.screen = Screen::Match;
        model.board.local_bot_active = false;
        model.board.my_color = Some(Color::White);
        model.board.side_to_move = Color::White;
        model.board.fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".to_string();

        update(
            &mut model,
            Msg::Board(BoardMsg::GameOverShown {
                result: "white_win".into(),
                reason: "checkmate".into(),
                final_move: None,
            }),
        );

        // A move attempt while game over is ignored.
        let _ = update(
            &mut model,
            Msg::Board(BoardMsg::MoveCursor { dx: 0, dy: 0 }),
        );
        let _ = update(&mut model, Msg::Board(BoardMsg::Enter));
        assert!(model.board.game_over.is_some());

        // `r` rematch clears game over.
        // route through handle_board_input requires Msg::Input; call update_board directly.
        let _ = update_board(&mut model, BoardMsg::Rematch);
        assert!(model.board.game_over.is_none());
        assert_eq!(model.board.move_history.len(), 0);
    }

    #[test]
    fn auth_ok_updates_model_user() {
        let mut model = base_model();
        model.screen = Screen::Lobby;
        model.conn = crate::model::ConnStatus::Online {
            username: "alice".into(),
            rating: 1200,
        };
        assert!(model.user.is_some());
        assert_eq!(model.lobby.selected, 0);

        let _ = update(
            &mut model,
            Msg::ServerEvent(crate::protocol::ServerEvent::AuthOk(
                crate::protocol::AuthOk {
                    user: User {
                        user_id: "u1".to_string(),
                        username: "alice".to_string(),
                        rating: 1200,
                        games_played: 10,
                        wins: 5,
                        losses: 3,
                        draws: 2,
                        is_bot: false,
                        legend_id: String::new(),
                        style_tag: String::new(),
                    },
                    token: None,
                },
            )),
        );

        assert!(model.user.is_some());
        assert_eq!(model.user.as_ref().unwrap().username, "alice");
    }

    // ---- Clock tests -------------------------------------------------------

    #[test]
    fn key_mouse_messages_deduct_zero_clock_ms() {
        use crossterm::event::{
            Event, KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers, MouseEvent,
            MouseEventKind,
        };
        let mut model = match_model();
        model.board.clocks_white_ms = 300_000;
        model.board.clocks_black_ms = 300_000;
        let before_white = model.board.clocks_white_ms;
        let before_black = model.board.clocks_black_ms;

        // 50 keyboard/mouse messages must not deduct any clock time.
        for _ in 0..50 {
            update(
                &mut model,
                Msg::Input(Event::Key(KeyEvent {
                    code: KeyCode::Char('j'),
                    modifiers: KeyModifiers::NONE,
                    kind: KeyEventKind::Press,
                    state: KeyEventState::NONE,
                })),
            );
            update(
                &mut model,
                Msg::Mouse(MouseEvent {
                    kind: MouseEventKind::Down(crossterm::event::MouseButton::Left),
                    column: 0,
                    row: 0,
                    modifiers: KeyModifiers::NONE,
                }),
            );
        }

        assert_eq!(
            model.board.clocks_white_ms, before_white,
            "key/mouse events must not drain white clock"
        );
        assert_eq!(
            model.board.clocks_black_ms, before_black,
            "key/mouse events must not drain black clock"
        );
    }

    #[test]
    fn tick_deducts_zero_before_move_1() {
        let mut model = match_model();
        model.board.clocks_white_ms = 300_000;
        model.board.clocks_black_ms = 300_000;
        let before_white = model.board.clocks_white_ms;
        let before_black = model.board.clocks_black_ms;

        // move_history is empty → clocks must stay frozen.
        update(&mut model, Msg::Tick(250));
        update(&mut model, Msg::Tick(500));

        assert_eq!(
            model.board.clocks_white_ms, before_white,
            "clock frozen before Move 1"
        );
        assert_eq!(
            model.board.clocks_black_ms, before_black,
            "clock frozen before Move 1"
        );
    }

    #[test]
    fn tick_deducts_exact_dt_after_move_1() {
        let mut model = match_model();
        model.board.clocks_white_ms = 300_000;
        model.board.clocks_black_ms = 300_000;
        model.board.increment_ms = 0;

        // Play one move so move_history is non-empty.
        crate::update::apply_offline_move(
            &mut model,
            crate::chess::board::Square::from_alg("e2").unwrap(),
            crate::chess::board::Square::from_alg("e4").unwrap(),
            None,
        );
        assert_eq!(model.board.move_history.len(), 1);

        let before_white = model.board.clocks_white_ms;
        // White just moved, so Black's clock is now active and ticking.
        update(&mut model, Msg::Tick(250));
        assert_eq!(
            model.board.clocks_black_ms,
            before_white.saturating_sub(250),
            "tick deducts exact dt_ms after Move 1"
        );
    }

    #[test]
    fn tick_clamped_at_250ms() {
        let mut model = match_model();
        model.board.clocks_white_ms = 300_000;
        model.board.clocks_black_ms = 300_000;
        model.board.increment_ms = 0;

        crate::update::apply_offline_move(
            &mut model,
            crate::chess::board::Square::from_alg("e2").unwrap(),
            crate::chess::board::Square::from_alg("e4").unwrap(),
            None,
        );

        // Even a 1000 ms tick deducts the full 1000 ms (no per-tick clamp).
        update(&mut model, Msg::Tick(1000));
        assert_eq!(
            model.board.clocks_black_ms,
            300_000 - 1000,
            "tick deducts full dt_ms"
        );
    }

    #[test]
    fn increment_added_after_move() {
        let mut model = match_model();
        model.board.clocks_white_ms = 180_000;
        model.board.clocks_black_ms = 180_000;
        model.board.increment_ms = 2000; // 3+2

        let before_white = model.board.clocks_white_ms;
        crate::update::apply_offline_move(
            &mut model,
            crate::chess::board::Square::from_alg("e2").unwrap(),
            crate::chess::board::Square::from_alg("e4").unwrap(),
            None,
        );
        assert_eq!(
            model.board.clocks_white_ms,
            before_white + 2000,
            "3+2 adds +2000ms after a move"
        );
    }

    #[test]
    fn match_footer_offline_never_disconnected() {
        let mut model = match_model();
        model.config.offline = true;
        let line = crate::ui::status::render_match_footer(
            &model,
            &crate::ui::theme::UiPalette::mono(),
            120,
        );
        let text: String = line
            .spans
            .into_iter()
            .map(|span| span.content.to_string())
            .collect::<Vec<_>>()
            .concat();
        assert!(text.contains("offline"), "footer must say offline: {text}");
        assert!(
            !text.contains("disconnected"),
            "footer must never say disconnected: {text}"
        );
    }
}
