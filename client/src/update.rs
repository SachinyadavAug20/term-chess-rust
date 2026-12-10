// Pure Elm-style update: `update(model, msg) -> (Model, Option<Cmd>)`.
// Zero IO, no tokio, no std::net, no std::fs.

use crate::chess::board::{Color, PieceKind, Square};
use crate::chess::engine::Engine;
use crate::chess::input::MoveCandidate;
use crate::command::Cmd;
use crate::message::{BoardMsg, LobbyMsg, Msg, PromoPiece};
use crate::model::{
    BoardModel, ConnStatus, GameOverModel, Model, PlayColor, Screen, CLOCKS, NO_CLOCK, OPPONENTS,
    PASS_AND_PLAY,
};
use crate::protocol::{ClientMsg, TimeControl};
use crossterm::event::Event;
use shakmaty::zobrist::{Zobrist64, ZobristHash};
use shakmaty::{EnPassantMode, Position};
use std::time::{Duration, Instant};

const TICK_MS: u64 = 250;
const ERROR_FLASH_MS: u64 = 600;
const CLOCK_TIMEOUT_MS: i32 = 0;

/// Apply a message to the model, returning the next model and an optional
/// command for the runtime to execute.
pub fn update(model: &mut Model, msg: Msg) -> Option<Cmd> {
    match msg {
        Msg::Tick => {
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
                *remaining = remaining.saturating_sub(TICK_MS as i32);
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
            model.conn = ConnStatus::Connecting;
            model.screen = Screen::Lobby;
            Some(Cmd::Connect {
                url: model.config.server_url.clone(),
                config: model.config.clone(),
            })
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
        Msg::HelpToggle => {
            model.show_help = !model.show_help;
            None
        }
        Msg::Lobby(msg) => update_lobby(model, msg),
        Msg::Board(msg) => update_board(model, msg),
        Msg::Quit => None,
        Msg::Input(event) => {
            return match model.screen {
                Screen::Connect => handle_connect_input(model, event.clone()),
                Screen::Lobby => handle_lobby_input(model, event.clone()),
                Screen::Match => handle_board_input(model, event.clone()),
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
    model.board.move_history.push(applied.san);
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
}

/// True when a pawn owned by `mover` is moving to the last rank.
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
                return crate::update::update(model, Msg::HelpToggle);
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
                return crate::update::update(model, Msg::HelpToggle);
            }
            KeyCode::Char('q') => {
                model.should_quit = true;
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
            KeyCode::Enter => {
                return crate::update::update(model, Msg::Lobby(LobbyMsg::StartMatch));
            }
            _ => {}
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
                    return crate::update::update(model, Msg::HelpToggle);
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
                return crate::update::update(model, Msg::HelpToggle);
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

    match model.screen {
        Screen::Match => {
            if let Some(sq) = screen_to_square(model, col, row) {
                handle_board_click(model, sq);
            }
        }
        Screen::Lobby => {
            handle_lobby_click(model, col, row);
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
    // If it's not the player's turn, ignore.
    if !model.board.my_turn() {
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

/// Handle lobby menu clicks by approximate row position.
fn handle_lobby_click(model: &mut Model, _col: u16, row: u16) {
    // Lobby menu rows are centered vertically; map row to opponent index.
    let menu_start = 2;
    let menu_row = row.saturating_sub(menu_start);
    if let Some(idx) = menu_row.checked_sub(0) {
        let n = OPPONENTS.len() + 1;
        if idx < n as u16 {
            model.lobby.selected = idx as usize;
        }
    }
}

fn update_lobby(model: &mut Model, msg: LobbyMsg) -> Option<Cmd> {
    match msg {
        LobbyMsg::SelectNext => {
            let n = OPPONENTS.len() + 1;
            model.lobby.selected = (model.lobby.selected + 1).rem_euclid(n);
            None
        }
        LobbyMsg::SelectPrev => {
            let n = OPPONENTS.len() + 1;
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
        LobbyMsg::StartMatch => {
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
    }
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
            if !model.board.my_turn() {
                return None;
            }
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
            for _ in 0..to_pop {
                b.position_history.pop();
                b.zobrist_history.pop();
                b.move_history.pop();
            }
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
            model.screen = Screen::Match;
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
        assert!(matches!(model.conn, ConnStatus::Connecting));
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
        let _ = update(&mut model, Msg::Tick);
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
        // PASS_AND_PLAY is index 4, need 4 SelectNext from 0.
        for _ in 0..4 {
            let _ = update(&mut model, Msg::Lobby(LobbyMsg::SelectNext));
        }
        assert_eq!(model.lobby.selected, PASS_AND_PLAY);
        // Wrap around.
        let _ = update(&mut model, Msg::Lobby(LobbyMsg::SelectNext));
        assert_eq!(model.lobby.selected, 0);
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
        assert_eq!(model.lobby.clock_idx, 0);
        let _ = update(&mut model, Msg::Lobby(LobbyMsg::CycleClockNext));
        assert_eq!(model.lobby.clock_idx, 1);
        for _ in 0..2 {
            let _ = update(&mut model, Msg::Lobby(LobbyMsg::CycleClockNext));
        }
        assert_eq!(model.lobby.clock_idx, NO_CLOCK);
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
        update(&mut model, Msg::Tick);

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
        assert!(model.user.is_none());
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
}
