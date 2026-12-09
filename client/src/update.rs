// Pure Elm-style update: `update(model, msg) -> (Model, Option<Cmd>)`.
// Zero IO, no tokio, no std::net, no std::fs.

use crate::chess::board::{Color, PieceKind, Square};
use crate::chess::engine::Engine;
use crate::chess::input::{parse_input, MoveCandidate};
use crate::command::Cmd;
use crate::message::{BoardMsg, LobbyMsg, Msg, PromoPiece};
use crate::model::{
    BoardModel, ChatMessage, ConnStatus, FocusMode, GameOverModel, LobbyItem, LobbyMode, Mode,
    Model, PlayColor, Screen,
};
use crate::protocol::{ClientMsg, QueueLeave};
use crossterm::event::Event;
use std::time::{Duration, Instant};

const TICK_MS: u64 = 250;
const ERROR_FLASH_MS: u64 = 600;
const MAX_INBOUND_PER_FRAME: usize = 256;
const CLOCK_TIMEOUT_MS: i32 = 0;

/// Apply a message to the model, returning the next model and an optional
/// command for the runtime to execute.
pub fn update(model: &mut Model, msg: Msg) -> Option<Cmd> {
    match msg {
        Msg::Tick => {
            // Advance the splash phase while the startup sequence is running.
            if model.splash.active {
                model.splash.tick();
            }
            // Advance the quick-match search elapsed time while searching.
            if let LobbyMode::SearchingQuickMatch {
                ref mut elapsed_s, ..
            } = model.lobby.mode
            {
                if let Some(start) = model.lobby.queue_start {
                    *elapsed_s = start.elapsed().as_secs();
                }
            }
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
            // Expire move flash after 300ms.
            if let Some(at) = model.board.move_flash_at {
                if at.elapsed() > Duration::from_millis(300) {
                    model.board.move_flash_from = None;
                    model.board.move_flash_to = None;
                    model.board.move_flash_at = None;
                }
            }
            // Local clock tick: only decrement the active side's clock, clamp
            // at 0. Clocks are frozen at move 0 (no moves played yet) so both
            // sides start cleanly at their initial time.
            if model.screen == Screen::Match
                && !model.board.game_over.shown
                && !model.board.move_history.is_empty()
            {
                let active = model.board.clocks_active;
                let remaining = match active {
                    Color::White => &mut model.board.clocks_white_ms,
                    Color::Black => &mut model.board.clocks_black_ms,
                };
                *remaining = remaining.saturating_sub(TICK_MS as i32);
                if *remaining <= CLOCK_TIMEOUT_MS {
                    *remaining = CLOCK_TIMEOUT_MS;
                    let loser = match active {
                        Color::White => "White",
                        Color::Black => "Black",
                    };
                    let winner = match active {
                        Color::White => "Black wins on time",
                        Color::Black => "White wins on time",
                    };
                    let _ = crate::update::update_board(
                        model,
                        crate::message::BoardMsg::GameOverShown {
                            result: winner.to_string(),
                            reason: format!("{loser} timed out"),
                            final_move: None,
                            rating_delta: 0,
                        },
                    );
                }
            }
            // Local bot move: when it is the bot's turn, spawn a background
            // thread to compute the move so the UI event loop never blocks.
            // The receiver is polled on each tick; when it fires, the move is
            // applied and the receiver is cleared.
            if model.board.local_bot_active
                && model.screen == Screen::Match
                && !model.board.game_over.shown
            {
                let bot_color = match model.board.my_color {
                    Some(Color::White) => Color::Black,
                    _ => Color::White,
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
            None
        }
        Msg::Render => None,
        Msg::ManualOpen => {
            model.manual.open();
            None
        }
        Msg::ManualClose => {
            model.manual.close();
            None
        }
        Msg::ManualScroll(delta) => {
            model.manual.scroll_by(delta);
            None
        }
        Msg::ManualPageDown => {
            model.manual.page_down();
            None
        }
        Msg::ManualPageUp => {
            model.manual.page_up();
            None
        }
        Msg::ManualTop => {
            model.manual.goto_top();
            None
        }
        Msg::ManualBottom => {
            model.manual.goto_bottom();
            None
        }
        Msg::ManualSearchStart => {
            model.manual.search_start(String::new());
            None
        }
        Msg::ManualSearchChar(c) => {
            model.manual.search_char(c);
            None
        }
        Msg::ManualSearchBackspace => {
            model.manual.search_backspace();
            None
        }
        Msg::ManualSearchCancel => {
            model.manual.search_cancel();
            None
        }
        Msg::ManualSearchNext => {
            model.manual.search_next();
            None
        }
        Msg::ManualSearchPrev => {
            model.manual.search_prev();
            None
        }
        Msg::BrowserOpen => {
            model.browser.open();
            model.screen = Screen::Browser;
            None
        }
        Msg::BrowserClose => {
            model.browser.close();
            if model.screen == Screen::Browser {
                model.screen = Screen::Lobby;
            }
            None
        }
        Msg::BrowserNextTab => {
            model.browser.cycle_tab();
            None
        }
        Msg::BrowserPrevTab => {
            model.browser.prev_tab();
            None
        }
        Msg::BrowserTabArchive => {
            model.browser.tab = crate::ui::browser::BrowserTab::Archive;
            None
        }
        Msg::BrowserTabOpenings => {
            model.browser.tab = crate::ui::browser::BrowserTab::Openings;
            None
        }
        Msg::BrowserTabGallery => {
            model.browser.tab = crate::ui::browser::BrowserTab::Gallery;
            None
        }
        Msg::ArchiveNext => {
            model.browser.archive.next();
            None
        }
        Msg::ArchivePrev => {
            model.browser.archive.prev();
            None
        }
        Msg::PaletteOpen => {
            model.palette.open();
            None
        }
        Msg::PaletteClose => {
            model.palette.close();
            None
        }
        Msg::PaletteChar(c) => {
            model.palette.input_char(c);
            None
        }
        Msg::PaletteBackspace => {
            model.palette.backspace();
            None
        }
        Msg::PaletteDelete => {
            model.palette.delete();
            None
        }
        Msg::PaletteLeft => {
            model.palette.left();
            None
        }
        Msg::PaletteRight => {
            model.palette.right();
            None
        }
        Msg::PaletteUp => {
            model.palette.up();
            None
        }
        Msg::PaletteDown => {
            model.palette.down();
            None
        }
        Msg::PaletteExecute => {
            if let Some(cmd) = model.palette.selected_command() {
                match cmd {
                    "skin" => {
                        model.board.board_skin = model.board.board_skin.next();
                        model.palette.close();
                    }
                    "pieces" => {
                        model.config.piece_style = model.config.piece_style.next();
                        model.palette.close();
                    }
                    "flip" => {
                        let _ = crate::update::update_board(model, crate::message::BoardMsg::Flip);
                        model.palette.close();
                    }
                    "zen" => {
                        model.board.zen_mode = !model.board.zen_mode;
                        model.palette.close();
                    }
                    "vfx" => {
                        model.palette.close();
                    }
                    "manual" => {
                        model.palette.close();
                        return crate::update::update(model, Msg::ManualOpen);
                    }
                    "browser" => {
                        model.palette.close();
                        return crate::update::update(model, Msg::BrowserOpen);
                    }
                    "save-pgn" => {
                        model.palette.close();
                    }
                    "copy-fen" => {
                        model.palette.close();
                    }
                    "rematch" => {
                        model.palette.close();
                        return crate::update::update_board(
                            model,
                            crate::message::BoardMsg::Rematch,
                        );
                    }
                    "resign" => {
                        model.palette.close();
                        return crate::update::update_board(
                            model,
                            crate::message::BoardMsg::Resign,
                        );
                    }
                    "lobby" => {
                        model.palette.close();
                        model.screen = Screen::Lobby;
                    }
                    "quit" => {
                        model.should_quit = true;
                    }
                    _ => {}
                }
            }
            None
        }
        Msg::Input(event) => {
            // Any input skips the startup splash immediately.
            if model.splash.active {
                model.splash.skip();
                return None;
            }
            use crossterm::event::{KeyCode, KeyModifiers};
            // Global Ctrl+C quit on every screen and mode.
            if let Event::Key(e) = &event {
                if e.modifiers.contains(KeyModifiers::CONTROL) && e.code == KeyCode::Char('c') {
                    model.should_quit = true;
                    return None;
                }
                // The manual pager is reachable from any screen.
                if model.manual.is_open() {
                    // While a `/` search is active, Esc/Enter cancel the
                    // search (keeping the manual open) before anything else.
                    if model.manual.has_search() {
                        match e.code {
                            KeyCode::Esc | KeyCode::Enter => {
                                return update(model, Msg::ManualSearchCancel);
                            }
                            KeyCode::Backspace => {
                                return update(model, Msg::ManualSearchBackspace);
                            }
                            KeyCode::Char(c) => {
                                return update(model, Msg::ManualSearchChar(c));
                            }
                            _ => {}
                        }
                    }
                    match e.code {
                        KeyCode::Char('q') | KeyCode::Esc => {
                            return update(model, Msg::ManualClose);
                        }
                        KeyCode::Char('j') | KeyCode::Down => {
                            return update(model, Msg::ManualScroll(1));
                        }
                        KeyCode::Char('k') | KeyCode::Up => {
                            return update(model, Msg::ManualScroll(-1));
                        }
                        KeyCode::PageDown => {
                            return update(model, Msg::ManualPageDown);
                        }
                        KeyCode::PageUp => {
                            return update(model, Msg::ManualPageUp);
                        }
                        KeyCode::Char('g') => {
                            return update(model, Msg::ManualTop);
                        }
                        KeyCode::Char('G') => {
                            return update(model, Msg::ManualBottom);
                        }
                        KeyCode::Char('/') => {
                            return update(model, Msg::ManualSearchStart);
                        }
                        KeyCode::Char('n') => {
                            return update(model, Msg::ManualSearchNext);
                        }
                        KeyCode::Char('N') => {
                            return update(model, Msg::ManualSearchPrev);
                        }
                        _ => {}
                    }
                } else if e.code == KeyCode::Char('m')
                    && !matches!(model.lobby.mode, LobbyMode::FriendRoomJoin { .. })
                {
                    return update(model, Msg::ManualOpen);
                }
                if model.screen == Screen::Lobby && e.code == KeyCode::Char('b') {
                    return update(model, Msg::BrowserOpen);
                }
                if e.modifiers.contains(KeyModifiers::CONTROL) && e.code == KeyCode::Char('k') {
                    return update(model, Msg::PaletteOpen);
                }
            }
            match model.screen {
                Screen::Connect => handle_connect_input(model, event),
                Screen::Lobby => handle_lobby_input(model, event),
                Screen::Match => handle_board_input(model, event),
                Screen::Browser => handle_browser_input(model, event),
            }
        }
        Msg::Mouse(event) => {
            handle_mouse_input(model, event);
            None
        }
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
                model.lobby.rating = u.rating;
                model.lobby.wins = u.wins;
                model.lobby.losses = u.losses;
                model.lobby.draws = u.draws;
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
            // Offline mode: user is already set in Model::new, no Auth needed.
            if model.config.offline {
                return None;
            }
            // Always auto-auth on connect when no user was supplied by the
            // server, so the session is authenticated before the user acts.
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
        Msg::Reconnecting {
            attempt,
            retry_in_ms,
        } => {
            model.conn = ConnStatus::Reconnecting {
                attempt,
                retry_in_s: retry_in_ms / 1000,
            };
            None
        }
        Msg::ReconnectNow => Some(Cmd::Close),
        Msg::ServerEvent(event) => handle_server_event(model, event),
        Msg::Error(msg) => {
            model.error = Some(msg);
            model.error_at = Some(Instant::now());
            None
        }
        Msg::Lobby(msg) => update_lobby(model, msg),
        Msg::Board(msg) => update_board(model, msg),
        Msg::ClearError => {
            model.error = None;
            model.error_at = None;
            None
        }
        Msg::HelpToggle => {
            model.show_help = !model.show_help;
            None
        }
        Msg::QuitConfirm { confirmed } => {
            if confirmed {
                model.screen = Screen::Connect;
            }
            None
        }
        Msg::Quit => None,
    }
}

/// Apply a move locally in offline mode using the shakmaty rules engine.
///
/// This is the single place that mutates the local position. It produces SAN
/// history, tracks captures, flips `side_to_move` exactly once (derived from
/// the resulting position), keeps `clocks_active` in sync, emits animation
/// events, and ends the game on checkmate/stalemate/insufficient material.
fn apply_offline_move(model: &mut Model, from: Square, to: Square, promotion: Option<PieceKind>) {
    use crate::chess::engine::Engine;
    use crate::model::AnimEvent;

    let engine = Engine::from_fen_or_start(&model.board.fen);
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
    let next_engine = Engine {
        pos: applied.next.clone(),
    };
    model.board.capture_badge = None;

    // Captured piece bookkeeping (keyed by the colour of the captured piece).
    if let Some(kind) = applied.capture {
        match mover {
            Color::White => model.board.captured_black.push(kind),
            Color::Black => model.board.captured_white.push(kind),
        }
        let value = match kind {
            PieceKind::Pawn => 1,
            PieceKind::Knight | PieceKind::Bishop => 3,
            PieceKind::Rook => 5,
            PieceKind::Queen => 9,
            PieceKind::King => 0,
        };
        model.board.capture_badge = Some((mover, value, Instant::now()));
        model.board.anim_events.push(AnimEvent::Capture {
            sq: applied.to,
            value,
        });
    }

    // Promotion shimmer.
    if applied.promotion.is_some() {
        model
            .board
            .anim_events
            .push(AnimEvent::Promotion { sq: applied.to });
    }

    // Castling shimmer.
    if let (Some((rook_from, rook_to)), true) = (applied.castle, true) {
        model.board.anim_events.push(AnimEvent::Castle {
            king: applied.to,
            rook: rook_from,
        });
        let _ = rook_to;
    }

    // Record SAN and commit the new position.
    model.board.move_history.push(applied.san);
    // The kind of the piece that moved, read from the pre-move board.
    let move_kind = model
        .board
        .board()
        .piece_at(applied.from)
        .map(|piece| piece.kind)
        .unwrap_or(PieceKind::Pawn);
    model.board.fen = next_engine.fen();
    model.board.position_history.push(next_engine.fen());
    model.board.last_move_from = Some(applied.from);
    model.board.last_move_to = Some(applied.to);
    model.board.in_check = applied.check;
    model.board.side_to_move = next_engine.turn();
    model.board.clocks_active = model.board.side_to_move;
    model.board.selected_square = None;
    model.board.legal_targets.clear();
    model.board.pending_move = None;
    model.board.promotion_overlay = false;
    model.board.square_typing_file = None;
    model.board.move_flash_from = Some(applied.from);
    model.board.move_flash_to = Some(applied.to);
    model.board.move_flash_at = Some(Instant::now());

    // Landing glow, and check pulse on the king that is now in check.
    model.board.anim_events.push(AnimEvent::Move {
        from: applied.from,
        to: applied.to,
        kind: move_kind,
        color: mover,
    });
    if applied.check && !applied.checkmate {
        if let Some(king) = next_engine.king_square(next_engine.turn()) {
            model.board.anim_events.push(AnimEvent::Check { sq: king });
        }
    }
    model.board.history_ply = model.board.move_history.len() as i32;

    // Terminal states.
    if applied.checkmate {
        let (result, reason) = match mover {
            Color::White => ("white_win", "checkmate — White wins"),
            Color::Black => ("black_win", "checkmate — Black wins"),
        };
        let final_move = model.board.move_history.last().cloned();
        crate::update::update_board(
            model,
            crate::message::BoardMsg::GameOverShown {
                result: result.to_string(),
                reason: reason.to_string(),
                final_move,
                rating_delta: 0,
            },
        );
    } else if applied.stalemate {
        let final_move = model.board.move_history.last().cloned();
        crate::update::update_board(
            model,
            crate::message::BoardMsg::GameOverShown {
                result: "draw".to_string(),
                reason: "stalemate".to_string(),
                final_move,
                rating_delta: 0,
            },
        );
    } else if applied.insufficient_material {
        let final_move = model.board.move_history.last().cloned();
        crate::update::update_board(
            model,
            crate::message::BoardMsg::GameOverShown {
                result: "draw".to_string(),
                reason: "insufficient material".to_string(),
                final_move,
                rating_delta: 0,
            },
        );
    }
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

/// Max number of inbound messages processed per frame.
pub fn max_inbound_per_frame() -> usize {
    MAX_INBOUND_PER_FRAME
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
        // Ctrl+C is handled globally above; ignore other control keys here.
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

        // Friend-room join input takes absolute priority over shortcuts.
        if let LobbyMode::FriendRoomJoin { ref mut input, .. } = model.lobby.mode {
            match e.code {
                KeyCode::Char(c) if c.is_ascii_alphanumeric() => {
                    if input.len() < 6 {
                        input.push(c.to_ascii_uppercase());
                    }
                    return None;
                }
                KeyCode::Backspace => {
                    input.pop();
                    return None;
                }
                KeyCode::Enter => {
                    let code = input.clone();
                    return Some(Cmd::Send(crate::protocol::ClientMsg::JoinFriendRoom(
                        crate::protocol::JoinFriendRoom { code },
                    )));
                }
                KeyCode::Esc => {
                    return crate::update::update(model, Msg::Lobby(LobbyMsg::CancelToBrowse));
                }
                _ => return None,
            }
        }

        match model.lobby.mode {
            LobbyMode::LegendSelect { .. } => match e.code {
                KeyCode::Char('j') | KeyCode::Down => {
                    return crate::update::update(model, Msg::Lobby(LobbyMsg::LegendNext));
                }
                KeyCode::Char('k') | KeyCode::Up => {
                    return crate::update::update(model, Msg::Lobby(LobbyMsg::LegendPrev));
                }
                KeyCode::Char('h') | KeyCode::Left | KeyCode::Char('l') | KeyCode::Right => {
                    return crate::update::update(model, Msg::Lobby(LobbyMsg::TogglePlayColor));
                }
                KeyCode::Enter => {
                    return crate::update::update(model, Msg::Lobby(LobbyMsg::StartBotMatch));
                }
                KeyCode::Esc => {
                    return crate::update::update(model, Msg::Lobby(LobbyMsg::CancelToBrowse));
                }
                _ => return None,
            },
            LobbyMode::SearchingQuickMatch { .. } => match e.code {
                KeyCode::Esc => {
                    return crate::update::update(model, Msg::Lobby(LobbyMsg::CancelToBrowse));
                }
                _ => return None,
            },
            LobbyMode::FriendRoomHost { .. } => match e.code {
                KeyCode::Esc => {
                    return crate::update::update(model, Msg::Lobby(LobbyMsg::CancelToBrowse));
                }
                _ => return None,
            },
            LobbyMode::Browse => {}
            LobbyMode::FriendRoomJoin { .. } => {}
        }

        let selected = model.lobby.selected;
        match e.code {
            KeyCode::Char('?') => {
                return crate::update::update(model, Msg::Lobby(LobbyMsg::ShowHelp));
            }
            KeyCode::Char('q') => {
                model.should_quit = true;
                return None;
            }
            KeyCode::Char('1') => {
                model.lobby.selected = LobbyItem::QuickMatch;
                return None;
            }
            KeyCode::Char('2') => {
                model.lobby.selected = LobbyItem::PlayVsLegend;
                return None;
            }
            KeyCode::Char('3') => {
                model.lobby.selected = LobbyItem::CreateFriendRoom;
                return None;
            }
            KeyCode::Char('4') => {
                model.lobby.selected = LobbyItem::JoinFriendRoom;
                return None;
            }
            KeyCode::Char('j') | KeyCode::Down => {
                return crate::update::update(model, Msg::Lobby(LobbyMsg::SelectNext));
            }
            KeyCode::Char('k') | KeyCode::Up => {
                return crate::update::update(model, Msg::Lobby(LobbyMsg::SelectPrev));
            }
            KeyCode::Char('h') | KeyCode::Left => {
                if selected == LobbyItem::QuickMatch {
                    return crate::update::update(model, Msg::Lobby(LobbyMsg::CycleTCPrev));
                }
            }
            KeyCode::Char('l') | KeyCode::Right => {
                if selected == LobbyItem::QuickMatch {
                    return crate::update::update(model, Msg::Lobby(LobbyMsg::CycleTCNext));
                }
            }
            KeyCode::Char('r') => {
                return crate::update::update(model, Msg::Lobby(LobbyMsg::ToggleRated));
            }
            KeyCode::Enter => match selected {
                LobbyItem::QuickMatch => match model.lobby.mode {
                    LobbyMode::SearchingQuickMatch { .. } => {
                        return crate::update::update(model, Msg::Lobby(LobbyMsg::QueueLeave));
                    }
                    _ => {
                        return crate::update::update(model, Msg::Lobby(LobbyMsg::QueueJoin));
                    }
                },
                LobbyItem::PlayVsLegend => {
                    return crate::update::update(model, Msg::Lobby(LobbyMsg::EnterLegendSelect));
                }
                LobbyItem::CreateFriendRoom => {
                    return crate::update::update(model, Msg::Lobby(LobbyMsg::CreateFriendRoom));
                }
                LobbyItem::JoinFriendRoom => {
                    return crate::update::update(model, Msg::Lobby(LobbyMsg::EnterFriendRoomJoin));
                }
            },
            KeyCode::Esc => {
                return crate::update::update(model, Msg::Lobby(LobbyMsg::CancelToBrowse));
            }
            _ => {}
        }
    }
    None
}

fn handle_browser_input(model: &mut Model, event: crossterm::event::Event) -> Option<Cmd> {
    use crossterm::event::{KeyCode, KeyEventKind};
    if let Event::Key(e) = &event {
        if e.kind != KeyEventKind::Press {
            return None;
        }
        match e.code {
            KeyCode::Char('1') => {
                return update(model, Msg::BrowserTabArchive);
            }
            KeyCode::Char('2') => {
                return update(model, Msg::BrowserTabOpenings);
            }
            KeyCode::Char('3') => {
                return update(model, Msg::BrowserTabGallery);
            }
            KeyCode::Tab => {
                return update(model, Msg::BrowserNextTab);
            }
            KeyCode::Char('q') | KeyCode::Esc => {
                return update(model, Msg::BrowserClose);
            }
            KeyCode::Char('j') | KeyCode::Down => {
                return update(model, Msg::ArchiveNext);
            }
            KeyCode::Char('k') | KeyCode::Up => {
                return update(model, Msg::ArchivePrev);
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
            if code == KeyCode::Char('r') && !model.board.game_over.shown {
                return crate::update::update_board(model, BoardMsg::Resign);
            }
            return None;
        }
        let b = &mut model.board;
        let focus = b.focus;
        let game_over = b.game_over.shown;

        // Post-game review: scrub historical plies with `[` / `]`.
        if b.review_mode {
            match code {
                KeyCode::Left | KeyCode::Char('[') => {
                    b.review_ply = b.review_ply.saturating_sub(1);
                    return None;
                }
                KeyCode::Right | KeyCode::Char(']') => {
                    let last = b.position_history.len().saturating_sub(1) as i32;
                    b.review_ply = (b.review_ply + 1).min(last);
                    if b.review_ply == last {
                        b.review_mode = false;
                    }
                    return None;
                }
                KeyCode::Esc => {
                    b.review_mode = false;
                    return crate::update::update_board(model, BoardMsg::LobbyFromGameOver);
                }
                KeyCode::Enter => {
                    b.review_mode = false;
                    b.game_over.shown = true;
                    return None;
                }
                _ => return None,
            }
        }
        match code {
            KeyCode::Char('?') => {
                return crate::update::update(model, Msg::HelpToggle);
            }
            KeyCode::Tab => {
                if focus == FocusMode::Board {
                    return crate::update::update_board(model, BoardMsg::CycleTarget);
                }
                return crate::update::update_board(model, BoardMsg::ToggleFocus);
            }
            KeyCode::Char(':') => {
                if !game_over && !matches!(model.conn, ConnStatus::Reconnecting { .. }) {
                    return crate::update::update_board(model, BoardMsg::CommandOpen);
                }
            }
            KeyCode::Char('q') => {
                // Quit the current game back to the lobby.
                if game_over {
                    return crate::update::update_board(model, BoardMsg::LobbyFromGameOver);
                }
                // q is reserved for square typing outside game over.
                return None;
            }
            KeyCode::Char('r') => {
                if game_over {
                    return crate::update::update_board(model, BoardMsg::Rematch);
                }
            }
            KeyCode::Char('l') => {
                if game_over {
                    return crate::update::update_board(model, BoardMsg::LobbyFromGameOver);
                }
            }
            KeyCode::Char('i') => {
                if game_over && !b.review_mode && !b.position_history.is_empty() {
                    b.review_mode = true;
                    b.review_ply = (b.position_history.len() as i32).saturating_sub(1);
                    b.game_over.shown = false;
                }
            }
            KeyCode::Esc => {
                if focus == FocusMode::Command {
                    return crate::update::update_board(model, BoardMsg::CommandCancel);
                }
                if focus == FocusMode::Chat {
                    return crate::update::update_board(
                        model,
                        BoardMsg::SetFocus(FocusMode::Board),
                    );
                }
                return crate::update::update_board(model, BoardMsg::Select);
            }
            _ => {}
        }

        // Focus-specific input
        match focus {
            FocusMode::Board => match code {
                // Square typing: file (a-h) sets pending file for two-char square jump.
                KeyCode::Char(c) if c.is_ascii_lowercase() && ('a'..='h').contains(&c) => {
                    model.board.square_typing_file = Some(c);
                    return None;
                }
                // Square typing: rank (1-8) jumps to the typed square.
                KeyCode::Char(c) if c.is_ascii_digit() && ('1'..='8').contains(&c) => {
                    if let Some(file) = model.board.square_typing_file.take() {
                        let file_idx = file as u8 - b'a';
                        let rank_idx = c as u8 - b'1';
                        let sq = Square(rank_idx * 8 + file_idx);
                        return crate::update::update_board(model, BoardMsg::JumpToSquare(sq));
                    }
                    return None;
                }
                // Piece-key cycling: uppercase P/N/B/R/Q/K jump to next movable piece
                // of that kind. Lowercase is reserved for square typing.
                KeyCode::Char('P') => {
                    return crate::update::update_board(model, BoardMsg::CyclePiece('p'));
                }
                KeyCode::Char('N') => {
                    return crate::update::update_board(model, BoardMsg::CyclePiece('n'));
                }
                KeyCode::Char('B') => {
                    return crate::update::update_board(model, BoardMsg::CyclePiece('b'));
                }
                KeyCode::Char('R') => {
                    return crate::update::update_board(model, BoardMsg::CyclePiece('r'));
                }
                KeyCode::Char('Q') => {
                    return crate::update::update_board(model, BoardMsg::CyclePiece('q'));
                }
                KeyCode::Char('K') => {
                    return crate::update::update_board(model, BoardMsg::CyclePiece('k'));
                }
                KeyCode::Char('a') => {
                    // Live reduced-motion toggle: disables particles, slides,
                    // shakes, sweeps and skill-bar easing.
                    if model.board.square_typing_file.is_none()
                        && !model.board.promotion_overlay
                        && !model.board.game_over.shown
                    {
                        model.config.reduced_motion = !model.config.reduced_motion;
                    }
                    return None;
                }
                KeyCode::Char('z') => {
                    // Zen Mode: hide the right sidebar so the board fills full
                    // width, letting pieces render at the next resolution tier.
                    if model.board.square_typing_file.is_none()
                        && !model.board.promotion_overlay
                        && !model.board.game_over.shown
                    {
                        model.board.zen_mode = !model.board.zen_mode;
                    }
                    return None;
                }
                // Cursor movement: arrow keys and vim-style hjkl.
                // Rank 0 = '1' is at the bottom of the screen, rank 7 = '8' at the top,
                // so increasing rank moves visually UP. Down arrow (and j) must decrease
                // rank to move visually down; Up arrow (and k) must increase rank to move up.
                KeyCode::Left | KeyCode::Char('h') => {
                    return crate::update::update_board(
                        model,
                        BoardMsg::MoveCursor { dx: -1, dy: 0 },
                    );
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    return crate::update::update_board(
                        model,
                        BoardMsg::MoveCursor { dx: 0, dy: -1 },
                    );
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    return crate::update::update_board(
                        model,
                        BoardMsg::MoveCursor { dx: 0, dy: 1 },
                    );
                }
                KeyCode::Right | KeyCode::Char('l') => {
                    return crate::update::update_board(
                        model,
                        BoardMsg::MoveCursor { dx: 1, dy: 0 },
                    );
                }
                KeyCode::Char('H') => {
                    return crate::update::update_board(
                        model,
                        BoardMsg::JumpCursor { dx: -4, dy: 0 },
                    );
                }
                KeyCode::Char('J') => {
                    return crate::update::update_board(
                        model,
                        BoardMsg::JumpCursor { dx: 0, dy: -4 },
                    );
                }
                KeyCode::Char('U') => {
                    return crate::update::update_board(
                        model,
                        BoardMsg::JumpCursor { dx: 0, dy: 4 },
                    );
                }
                KeyCode::Char('L') => {
                    return crate::update::update_board(
                        model,
                        BoardMsg::JumpCursor { dx: 4, dy: 0 },
                    );
                }
                KeyCode::Char('F') => {
                    return crate::update::update_board(model, BoardMsg::Flip);
                }
                KeyCode::Char('v') => {
                    return crate::update::update_board(model, BoardMsg::CyclePieceStyle);
                }
                KeyCode::Char('s') => {
                    return crate::update::update_board(model, BoardMsg::CycleSkin);
                }
                KeyCode::Char('E') => {
                    return crate::update::update_board(model, BoardMsg::ToggleMaterial);
                }
                KeyCode::Char('c') | KeyCode::Enter => {
                    return crate::update::update_board(model, BoardMsg::Enter);
                }
                KeyCode::Char(c) => {
                    if model.board.promotion_overlay {
                        match c.to_ascii_lowercase() {
                            'q' => {
                                return crate::update::update_board(
                                    model,
                                    BoardMsg::Promote(PromoPiece::Queen),
                                )
                            }
                            'r' => {
                                return crate::update::update_board(
                                    model,
                                    BoardMsg::Promote(PromoPiece::Rook),
                                )
                            }
                            'b' => {
                                return crate::update::update_board(
                                    model,
                                    BoardMsg::Promote(PromoPiece::Bishop),
                                )
                            }
                            'n' => {
                                return crate::update::update_board(
                                    model,
                                    BoardMsg::Promote(PromoPiece::Knight),
                                )
                            }
                            _ => return None,
                        }
                    } else {
                        return crate::update::update_board(model, BoardMsg::InputChar(c));
                    }
                }
                KeyCode::Backspace => {
                    return crate::update::update_board(model, BoardMsg::Backspace);
                }
                _ => return None,
            },
            FocusMode::Chat => match code {
                KeyCode::Char(c) => {
                    return crate::update::update_board(model, BoardMsg::ChatInput(c));
                }
                KeyCode::Backspace => {
                    return crate::update::update_board(model, BoardMsg::ChatBackspace);
                }
                KeyCode::Enter => {
                    return crate::update::update_board(model, BoardMsg::ChatSend);
                }
                KeyCode::Up => {
                    return crate::update::update_board(model, BoardMsg::ChatScroll(-1));
                }
                KeyCode::Down => {
                    return crate::update::update_board(model, BoardMsg::ChatScroll(1));
                }
                _ => return None,
            },
            FocusMode::Command => match code {
                KeyCode::Char(c) => {
                    return crate::update::update_board(model, BoardMsg::CommandInput(c));
                }
                KeyCode::Backspace => {
                    return crate::update::update_board(model, BoardMsg::CommandBackspace);
                }
                KeyCode::Enter => {
                    return crate::update::update_board(model, BoardMsg::CommandExecute);
                }
                _ => return None,
            },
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

    // Game over modal button clicks take priority over board clicks.
    if model.screen == Screen::Match && model.board.game_over.shown {
        let (tw, th) = crossterm::terminal::size().unwrap_or((80, 24));
        if let Some(modal) =
            crate::view::game_over_modal_rect(ratatui::layout::Rect::new(0, 0, tw, th))
        {
            if col >= modal.left()
                && col < modal.right()
                && row >= modal.top()
                && row < modal.bottom()
            {
                let mx = modal.left();
                // Buttons: "[r] rematch   [l] lobby   [q] quit" on the bottom text line(s).
                if row >= modal.top() + 5 && row < modal.bottom() - 1 {
                    if col >= mx + 2 && col < mx + 15 {
                        let _ = update_board(model, BoardMsg::Rematch);
                    } else if col >= mx + 16 && col < mx + 25 {
                        let _ = update_board(model, BoardMsg::LobbyFromGameOver);
                    } else if col >= mx + 26 && col < mx + 34 {
                        model.should_quit = true;
                    }
                    return;
                }
                return; // click on modal but not on a button
            }
        }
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
    if model.board.side_to_move != model.board.my_color.unwrap_or(Color::White) {
        return;
    }

    let my_color = model.board.my_color.unwrap_or(Color::White);
    let board = model.board.board();

    // If a piece is already selected and this square is a legal target, move there.
    if let Some(from) = model.board.selected_square {
        if model.board.legal_targets.contains(&sq) {
            if model.board.local_bot_active || model.config.offline {
                apply_offline_move(model, from, sq, None);
            }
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
    // Lobby menu rows are centered vertically. Approximate row positions:
    // Row 0: header (termchess + user info)
    // Row 1-4: menu items (Quick Match, Play vs Legend, Create Friend Room, Join Friend Room)
    // We map row offsets to menu items.
    let menu_start = 2; // Approximate row where menu starts
    let menu_row = row.saturating_sub(menu_start);
    if menu_row < 4 {
        match menu_row {
            0 => {
                model.lobby.selected = crate::model::LobbyItem::QuickMatch;
            }
            1 => {
                model.lobby.selected = crate::model::LobbyItem::PlayVsLegend;
            }
            2 => {
                model.lobby.selected = crate::model::LobbyItem::CreateFriendRoom;
            }
            3 => {
                model.lobby.selected = crate::model::LobbyItem::JoinFriendRoom;
                model.lobby.mode = crate::model::LobbyMode::FriendRoomJoin {
                    input: String::new(),
                    error: None,
                };
            }
            _ => {}
        }
    }
}

fn update_lobby(model: &mut Model, msg: LobbyMsg) -> Option<Cmd> {
    match msg {
        LobbyMsg::ToggleRated => {
            model.lobby.rated = !model.lobby.rated;
            None
        }
        LobbyMsg::SelectTimeControl(idx) => {
            if idx < model.lobby.time_controls.len() {
                model.lobby.time_control_idx = idx;
            }
            None
        }
        LobbyMsg::QueueJoin => {
            model.lobby.mode = LobbyMode::SearchingQuickMatch { elapsed_s: 0 };
            model.lobby.queue_start = Some(Instant::now());
            Some(Cmd::Send(ClientMsg::QueueJoin(
                crate::protocol::QueueJoin {
                    time_control: model.lobby.time_control().clone(),
                    rated: Some(model.lobby.rated),
                },
            )))
        }
        LobbyMsg::QueueLeave => {
            model.lobby.mode = LobbyMode::Browse;
            model.lobby.queue_start = None;
            Some(Cmd::Send(ClientMsg::QueueLeave(QueueLeave)))
        }
        LobbyMsg::CreateFriendRoom => {
            let tc = model.lobby.time_control().clone();
            let code = util::friend_code();
            model.lobby.mode = LobbyMode::FriendRoomHost { code: code.clone() };
            Some(Cmd::Send(ClientMsg::CreateFriendRoom(
                crate::protocol::CreateFriendRoom {
                    time_control: tc,
                    color_pref: "random".into(),
                    rated: Some(model.lobby.rated),
                },
            )))
        }
        LobbyMsg::JoinFriendRoom => match &model.lobby.mode {
            LobbyMode::FriendRoomJoin { input, .. } => {
                let code = input.trim().to_string();
                if code.is_empty() {
                    model.error = Some("enter a friend-room code".into());
                    model.error_at = Some(Instant::now());
                    return None;
                }
                model.lobby.mode = LobbyMode::Browse;
                Some(Cmd::Send(ClientMsg::JoinFriendRoom(
                    crate::protocol::JoinFriendRoom { code },
                )))
            }
            _ => None,
        },
        LobbyMsg::SetLiveMatches(n) => {
            model.lobby.live_matches = n;
            None
        }
        LobbyMsg::SelectNext => {
            if matches!(model.lobby.mode, LobbyMode::Browse) {
                model.lobby.selected = model.lobby.selected.next();
            }
            None
        }
        LobbyMsg::SelectPrev => {
            if matches!(model.lobby.mode, LobbyMode::Browse) {
                model.lobby.selected = model.lobby.selected.prev();
            }
            None
        }
        LobbyMsg::CycleTCNext => {
            let n = (model.lobby.time_control_idx + 1).rem_euclid(model.lobby.time_controls.len());
            model.lobby.time_control_idx = n;
            None
        }
        LobbyMsg::CycleTCPrev => {
            let n = model
                .lobby
                .time_control_idx
                .saturating_sub(1)
                .rem_euclid(model.lobby.time_controls.len());
            model.lobby.time_control_idx = n;
            None
        }
        LobbyMsg::ShowHelp => {
            model.show_help = !model.show_help;
            None
        }
        LobbyMsg::EnterLegendSelect => {
            model.lobby.mode = LobbyMode::LegendSelect {
                selected_idx: 0,
                play_as: PlayColor::default(),
            };
            None
        }
        LobbyMsg::CancelToBrowse => {
            model.lobby.mode = LobbyMode::Browse;
            model.lobby.selected = LobbyItem::QuickMatch;
            model.lobby.queue_start = None;
            model.lobby.error = None;
            model.lobby.error_at = None;
            None
        }
        LobbyMsg::LegendNext => {
            if let LobbyMode::LegendSelect {
                ref mut selected_idx,
                ..
            } = model.lobby.mode
            {
                let n = (*selected_idx + 1).rem_euclid(crate::model::LEGENDS.len());
                *selected_idx = n;
            }
            None
        }
        LobbyMsg::LegendPrev => {
            if let LobbyMode::LegendSelect {
                ref mut selected_idx,
                ..
            } = model.lobby.mode
            {
                let n = selected_idx
                    .saturating_sub(1)
                    .rem_euclid(crate::model::LEGENDS.len());
                *selected_idx = n;
            }
            None
        }
        LobbyMsg::TogglePlayColor => {
            if let LobbyMode::LegendSelect {
                ref mut play_as, ..
            } = model.lobby.mode
            {
                *play_as = match play_as {
                    PlayColor::White => PlayColor::Random,
                    PlayColor::Random => PlayColor::Black,
                    PlayColor::Black => PlayColor::White,
                };
            }
            None
        }
        LobbyMsg::StartBotMatch => {
            let (legend_idx, play_as) = match model.lobby.mode {
                LobbyMode::LegendSelect {
                    selected_idx,
                    play_as,
                } => (selected_idx, play_as),
                _ => return None,
            };
            let legend = crate::model::LEGENDS[legend_idx % crate::model::LEGENDS.len()];
            let bot_color = match play_as {
                PlayColor::White => Color::Black,
                PlayColor::Black => Color::White,
                PlayColor::Random => Color::Black,
            };
            // Fully reset the board so a new game never carries over a stale
            // game-over overlay, old move history, or a drained clock.
            model.board = BoardModel::new();
            let tc = model.lobby.time_control();
            model.board.clocks_white_ms = tc.initial_ms;
            model.board.clocks_black_ms = tc.initial_ms;
            model.board.clocks_active = Color::White;
            model.board.my_color = Some(match bot_color {
                Color::White => Color::Black,
                Color::Black => Color::White,
            });
            model.board.side_to_move = Color::White;
            model.board.opponent_is_bot = true;
            model.board.opponent_name = legend.1.to_string();
            model.board.opponent_style = legend.2.to_string();
            model.board.local_bot_active = true;
            model.board.local_bot_legend = legend.0.to_string();
            model.board.bot_thinking = bot_color == Color::White;
            model.screen = Screen::Match;
            return None;
        }
        LobbyMsg::EnterFriendRoomJoin => {
            model.lobby.mode = LobbyMode::FriendRoomJoin {
                input: String::new(),
                error: None,
            };
            None
        }
        LobbyMsg::SetUser(user) => {
            model.user = Some(user.clone());
            model.lobby.rating = user.rating;
            model.lobby.wins = user.wins;
            model.lobby.losses = user.losses;
            model.lobby.draws = user.draws;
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
            // Keep any active selection so arrow keys can choose a target
            // after Enter has selected the moving piece.
            None
        }
        BoardMsg::JumpCursor { dx, dy } => {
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
            // White cannot move when it's not their turn.
            if model.board.side_to_move != model.board.my_color.unwrap_or(Color::White) {
                return None;
            }
            if let Some(from) = model.board.selected_square {
                let to = model.board.cursor_square;
                // Check if this is a legal target
                if model.board.legal_targets.contains(&to) {
                    if model.board.local_bot_active || model.config.offline {
                        // Apply the move locally for offline/bot play.
                        apply_offline_move(model, from, to, None);
                        return None;
                    }
                    let cand = MoveCandidate {
                        from,
                        to,
                        promotion: None,
                    };
                    let cmd = Some(Cmd::Send(ClientMsg::MakeMove(crate::protocol::MakeMove {
                        match_id: String::new(),
                        from: from.to_alg(),
                        to: to.to_alg(),
                        promotion: None,
                    })));
                    model.board.selected_square = None;
                    model.board.legal_targets.clear();
                    model.board.pending_move = Some(cand);
                    cmd
                } else {
                    model.board.selected_square = None;
                    None
                }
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
        BoardMsg::SubmitInput => {
            let input = std::mem::take(&mut model.board.move_input);
            let board = model.board.board();
            match parse_input(&input, &board) {
                Ok(cand) => {
                    if model.board.local_bot_active || model.config.offline {
                        // Block if it's not the player's turn.
                        if model.board.side_to_move != model.board.my_color.unwrap_or(Color::White)
                        {
                            return None;
                        }
                        apply_offline_move(model, cand.from, cand.to, cand.promotion);
                        return None;
                    }
                    let cmd = Some(Cmd::Send(ClientMsg::MakeMove(crate::protocol::MakeMove {
                        match_id: String::new(),
                        from: cand.from.to_alg(),
                        to: cand.to.to_alg(),
                        promotion: cand
                            .promotion
                            .map(|p| match p {
                                crate::chess::board::PieceKind::Queen => "q",
                                crate::chess::board::PieceKind::Rook => "r",
                                crate::chess::board::PieceKind::Bishop => "b",
                                crate::chess::board::PieceKind::Knight => "n",
                                _ => "q",
                            })
                            .map(|s| s.to_string()),
                    })));
                    model.board.pending_move = Some(cand);
                    cmd
                }
                Err(e) => {
                    model.board.error_flash = Some(e.to_string());
                    model.board.error_flash_at = Some(Instant::now());
                    None
                }
            }
        }
        BoardMsg::Promote(piece) => {
            let promo = match piece {
                PromoPiece::Queen => crate::chess::board::PieceKind::Queen,
                PromoPiece::Rook => crate::chess::board::PieceKind::Rook,
                PromoPiece::Bishop => crate::chess::board::PieceKind::Bishop,
                PromoPiece::Knight => crate::chess::board::PieceKind::Knight,
            };
            if model.board.local_bot_active || model.config.offline {
                let cand = model.board.pending_move.take()?;
                model.board.promotion_overlay = false;
                apply_offline_move(model, cand.from, cand.to, Some(promo));
                return None;
            }
            let b = &mut model.board;
            let cand = b.pending_move.take()?;
            let cmd = Some(Cmd::Send(ClientMsg::MakeMove(crate::protocol::MakeMove {
                match_id: String::new(),
                from: cand.from.to_alg(),
                to: cand.to.to_alg(),
                promotion: Some(match promo {
                    crate::chess::board::PieceKind::Queen => "q".to_string(),
                    crate::chess::board::PieceKind::Rook => "r".to_string(),
                    crate::chess::board::PieceKind::Bishop => "b".to_string(),
                    crate::chess::board::PieceKind::Knight => "n".to_string(),
                    _ => "q".to_string(),
                }),
            })));
            b.promotion_overlay = false;
            cmd
        }
        BoardMsg::CancelPromotion => {
            model.board.promotion_overlay = false;
            model.board.pending_move = None;
            None
        }
        BoardMsg::SetLegalTargets(squares) => {
            model.board.legal_targets = squares;
            None
        }
        BoardMsg::ApplySync {
            fen,
            last_move_from,
            last_move_to,
            in_check,
        } => {
            let b = &mut model.board;
            b.fen = fen.clone();
            b.position_history = vec![fen];
            b.review_mode = false;
            b.review_ply = 0;
            b.last_move_from = last_move_from.and_then(|s| Square::from_alg(&s));
            b.last_move_to = last_move_to.and_then(|s| Square::from_alg(&s));
            b.in_check = in_check;
            b.selected_square = None;
            b.legal_targets.clear();
            b.pending_move = None;
            b.promotion_overlay = false;
            None
        }
        BoardMsg::ClearBoardError => {
            model.board.error_flash = None;
            model.board.error_flash_at = None;
            None
        }
        BoardMsg::ToggleFocus => {
            let b = &mut model.board;
            b.focus = match b.focus {
                FocusMode::Board => FocusMode::Chat,
                FocusMode::Chat => FocusMode::Board,
                FocusMode::Command => FocusMode::Board,
            };
            None
        }
        BoardMsg::SetFocus(mode) => {
            model.board.focus = mode;
            if mode == FocusMode::Board {
                model.mode = Mode::Normal;
            }
            None
        }
        BoardMsg::ChatInput(c) => {
            let b = &mut model.board;
            b.focus = FocusMode::Chat;
            b.chat.draft.push(c);
            model.mode = Mode::Insert;
            None
        }
        BoardMsg::ChatBackspace => {
            let b = &mut model.board;
            b.chat.draft.pop();
            None
        }
        BoardMsg::ChatSend => {
            let b = &mut model.board;
            let text = std::mem::take(&mut b.chat.draft);
            if !text.trim().is_empty() {
                let cmd = Some(Cmd::Send(ClientMsg::SendChat(crate::protocol::SendChat {
                    match_id: String::new(),
                    text,
                })));
                b.chat.at_bottom = true;
                b.chat.scroll_offset = 0;
                cmd
            } else {
                None
            }
        }
        BoardMsg::ChatScroll(delta) => {
            let b = &mut model.board;
            let new_offset = (b.chat.scroll_offset as i32 + delta as i32).max(0) as usize;
            b.chat.scroll_offset = new_offset;
            b.chat.at_bottom = new_offset == 0;
            if b.chat.at_bottom {
                b.chat.unread_count = 0;
            }
            None
        }
        BoardMsg::CommandOpen => {
            let b = &mut model.board;
            b.focus = FocusMode::Command;
            b.command.open = true;
            b.command.input.clear();
            b.command.error = None;
            model.mode = Mode::Command;
            None
        }
        BoardMsg::CommandInput(c) => {
            let b = &mut model.board;
            b.focus = FocusMode::Command;
            b.command.input.push(c);
            None
        }
        BoardMsg::CommandBackspace => {
            let b = &mut model.board;
            b.command.input.pop();
            None
        }
        BoardMsg::CommandExecute => {
            let b = &mut model.board;
            let input = std::mem::take(&mut b.command.input);
            b.command.error = None;
            b.command.open = false;
            b.focus = FocusMode::Board;
            model.mode = Mode::Normal;
            dispatch_command(model, &input)
        }
        BoardMsg::CommandCancel => {
            let b = &mut model.board;
            b.focus = FocusMode::Board;
            b.command.input.clear();
            b.command.error = None;
            b.command.open = false;
            model.mode = Mode::Normal;
            None
        }
        BoardMsg::Resign => {
            model.board.resign_confirm.shown = true;
            model.board.promotion_overlay = false;
            model.board.game_over.shown = false;
            model.board.anim_events.push(crate::model::AnimEvent::Modal);
            None
        }
        BoardMsg::ResignConfirm { confirmed } => {
            model.board.resign_confirm.shown = false;
            if confirmed {
                Some(Cmd::Send(ClientMsg::Resign(crate::protocol::Resign {
                    match_id: String::new(),
                })))
            } else {
                None
            }
        }
        BoardMsg::GameOverShown {
            result,
            reason,
            final_move,
            rating_delta,
        } => {
            let b = &mut model.board;
            // Modal exclusivity: dismiss all other modals when game over appears.
            b.resign_confirm.shown = false;
            b.promotion_overlay = false;
            b.game_over = GameOverModel {
                result,
                reason,
                final_move,
                rating_delta,
                shown: true,
            };
            b.anim_events.push(crate::model::AnimEvent::Modal);
            b.anim_events.push(crate::model::AnimEvent::GameOver);
            None
        }
        BoardMsg::Rematch => {
            // Reset the board to the starting position so a fresh game is
            // playable. Preserve bot/colour settings for bot/offline rematches.
            let my_color = model.board.my_color;
            let opponent_is_bot = model.board.opponent_is_bot;
            let opponent_name = model.board.opponent_name.clone();
            let opponent_style = model.board.opponent_style.clone();
            let local_bot_active = model.board.local_bot_active;
            let local_bot_legend = model.board.local_bot_legend.clone();
            let bot_thinking =
                model.board.local_bot_active && model.board.my_color == Some(Color::White);

            model.board = BoardModel::new();
            let tc = model.lobby.time_control();
            model.board.clocks_white_ms = tc.initial_ms;
            model.board.clocks_black_ms = tc.initial_ms;
            model.board.clocks_active = Color::White;
            model.board.my_color = my_color;
            model.board.side_to_move = Color::White;
            model.board.opponent_is_bot = opponent_is_bot;
            model.board.opponent_name = opponent_name;
            model.board.opponent_style = opponent_style;
            model.board.local_bot_active = local_bot_active;
            model.board.local_bot_legend = local_bot_legend;
            model.board.bot_thinking = bot_thinking;
            model.board.focus = FocusMode::Board;
            None
        }
        BoardMsg::LobbyFromGameOver => {
            model.board.game_over.shown = false;
            model.screen = Screen::Lobby;
            None
        }
        BoardMsg::CyclePiece(kind_char) => {
            // Block if it's not the player's turn.
            if model.board.side_to_move != model.board.my_color.unwrap_or(Color::White) {
                return None;
            }
            let my_color = model.board.my_color.unwrap_or(Color::White);
            let kind = match kind_char {
                'p' => PieceKind::Pawn,
                'n' => PieceKind::Knight,
                'b' => PieceKind::Bishop,
                'r' => PieceKind::Rook,
                'q' => PieceKind::Queen,
                'k' => PieceKind::King,
                _ => return None,
            };
            let board = model.board.board();
            let movable: Vec<Square> = (0..64u8)
                .map(Square)
                .filter(|sq| {
                    matches!(
                        board.piece_at(*sq),
                        Some(p) if p.color == my_color && p.kind == kind
                    )
                })
                .filter(|sq| !engine_legal_targets(model, *sq).is_empty())
                .collect();
            if movable.is_empty() {
                return None;
            }
            let current_idx = model
                .board
                .selected_square
                .and_then(|s| movable.iter().position(|&m| m == s));
            let next_idx = match current_idx {
                Some(i) => (i + 1) % movable.len(),
                None => 0,
            };
            let next_sq = movable[next_idx];
            model.board.cursor_square = next_sq;
            model.board.selected_square = Some(next_sq);
            model.board.legal_targets = engine_legal_targets(model, next_sq);
            None
        }
        BoardMsg::JumpToSquare(sq) => {
            model.board.square_typing_file = None;
            model.board.cursor_square = sq;
            handle_board_click(model, sq);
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
        BoardMsg::CyclePieceStyle => {
            let config = &mut model.config;
            config.piece_style = config.piece_style.next();
            None
        }
        BoardMsg::CycleSkin => {
            model.board.board_skin = model.board.board_skin.next();
            None
        }
        BoardMsg::ToggleMaterial => {
            model.board.show_material = !model.board.show_material;
            None
        }
    }
}

fn dispatch_command(model: &mut Model, input: &str) -> Option<Cmd> {
    let parts: Vec<&str> = input.split_whitespace().collect();
    if parts.is_empty() {
        return None;
    }
    let cmd = parts[0].to_lowercase();
    match cmd.as_str() {
        "resign" => {
            model.board.resign_confirm.shown = true;
            None
        }
        "quit" => {
            model.board.resign_confirm.shown = true;
            None
        }
        "draw" => Some(Cmd::Send(ClientMsg::RequestDraw(
            crate::protocol::RequestDraw {
                match_id: String::new(),
            },
        ))),
        "flip" => {
            model.board.orientation_white_bottom = !model.board.orientation_white_bottom;
            None
        }
        "ascii" => {
            model.config.ascii = !model.config.ascii;
            None
        }
        "help" => {
            model.show_help = true;
            None
        }
        "reconnect" => Some(Cmd::Send(ClientMsg::ResumeMatch(
            crate::protocol::ResumeMatch {
                match_id: String::new(),
            },
        ))),
        "debug" => {
            model.error = Some(format!("debug: {:?}", model.board.focus));
            model.error_at = Some(Instant::now());
            None
        }
        _ => {
            model.board.command.error = Some(format!("unknown command: {cmd}"));
            None
        }
    }
}

fn handle_server_event(model: &mut Model, event: crate::protocol::ServerEvent) -> Option<Cmd> {
    use crate::protocol::ServerEvent::*;
    match event {
        MatchFound(mf) => {
            model.lobby.mode = LobbyMode::Browse;
            model.lobby.queue_start = None;
            model.user = Some(mf.you.clone());
            model.lobby.rating = mf.you.rating;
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
            model.board.opponent_style = mf.opponent.style_tag.clone();
            Some(Cmd::SetMatchId(mf.match_id.clone()))
        }
        BoardStateSync(sync) => {
            let b = &mut model.board;
            b.fen = sync.fen;
            let lm = &sync.last_move;
            b.last_move_from = Square::from_alg(&lm.from);
            b.last_move_to = Square::from_alg(&lm.to);
            b.in_check = sync.check;
            b.bot_thinking = b.opponent_is_bot
                && sync.turn
                    != match b.my_color {
                        Some(Color::White) => "white",
                        Some(Color::Black) => "black",
                        None => "",
                    };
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
            // Captured pieces
            b.captured_white.clear();
            b.captured_black.clear();
            b.capture_badge = None;
            for (color, pieces) in &sync.captured {
                let kind = if color == "white" {
                    Color::White
                } else {
                    Color::Black
                };
                for p in pieces {
                    let piece_kind = match p.as_str() {
                        "p" => PieceKind::Pawn,
                        "n" => PieceKind::Knight,
                        "b" => PieceKind::Bishop,
                        "r" => PieceKind::Rook,
                        "q" => PieceKind::Queen,
                        "k" => PieceKind::King,
                        _ => continue,
                    };
                    match kind {
                        Color::White => b.captured_white.push(piece_kind),
                        Color::Black => b.captured_black.push(piece_kind),
                    }
                }
            }
            None
        }
        ChatBroadcast(cb) => {
            let b = &mut model.board;
            b.chat.push(ChatMessage {
                id: cb.seq as u64,
                user: Some(cb.from_username.clone()),
                text: cb.text,
                system: cb.system,
                timestamp: Instant::now(),
            });
            None
        }
        GameOver(go) => {
            let b = &mut model.board;
            let color_key = match b.my_color {
                Some(Color::White) => "white",
                Some(Color::Black) => "black",
                None => "",
            };
            let rating_delta = go.rating_delta.get(color_key).copied().unwrap_or(0);
            let final_move = go.pgn.split_whitespace().last().map(|s| s.to_string());
            let _ = crate::update::update_board(
                model,
                BoardMsg::GameOverShown {
                    result: go.result,
                    reason: go.reason,
                    final_move,
                    rating_delta,
                },
            );
            None
        }
        Error(err) => {
            model.error = Some(err.message);
            model.error_at = Some(Instant::now());
            None
        }
        FriendRoomCreated(frc) => {
            model.lobby.mode = LobbyMode::FriendRoomHost { code: frc.code };
            None
        }
        FriendRoomJoined(_) => None,
        MoveApplied(_) => None,
        OpponentDisconnected(_) => {
            model.conn = ConnStatus::Reconnecting {
                attempt: 1,
                retry_in_s: 30,
            };
            None
        }
        OpponentReconnected(_) => {
            if let Some(u) = &model.user {
                model.conn = ConnStatus::Online {
                    username: u.username.clone(),
                    rating: u.rating,
                };
            }
            None
        }
        DrawOffer(_) => None,
        ServerNotice(notice) => {
            model.error = Some(notice.text);
            model.error_at = Some(Instant::now());
            None
        }
        Pong(_) => None,
        AuthOk(auth_ok) => {
            model.user = Some(auth_ok.user.clone());
            model.lobby.rating = auth_ok.user.rating;
            model.lobby.wins = auth_ok.user.wins;
            model.lobby.losses = auth_ok.user.losses;
            model.lobby.draws = auth_ok.user.draws;
            model.conn = ConnStatus::Online {
                username: auth_ok.user.username.clone(),
                rating: auth_ok.user.rating,
            };
            None
        }
        Unknown { kind, .. } => {
            model.error = Some(format!("unknown server event: {kind}"));
            model.error_at = Some(Instant::now());
            None
        }
    }
}

pub mod util {
    /// Generate a 6-char Crockford base32 friend-room code.
    pub fn friend_code() -> String {
        const CHARS: &[u8] = b"23456789CFGHJMPQRVWX";
        let mut state = std::time::SystemTime::now()
            .elapsed()
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0)
            .wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut code = String::with_capacity(6);
        for _ in 0..6 {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let idx = ((state >> 33) % CHARS.len() as u64) as usize;
            code.push(CHARS[idx] as char);
        }
        code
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
            no_splash: false,
            engine: None,
        })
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
        assert_eq!(model.lobby.rating, 1500);
        assert_eq!(model.lobby.wld(), "5W 3L 2D");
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
    fn queue_toggle_and_elapsed() {
        let mut model = base_model();
        let _ = update(&mut model, Msg::Connect);
        let cmd = update(&mut model, Msg::Lobby(LobbyMsg::QueueJoin));
        assert!(
            matches!(model.lobby.mode, LobbyMode::SearchingQuickMatch { .. }),
            "expected SearchingQuickMatch, got {:?}",
            model.lobby.mode
        );
        assert!(cmd.is_some());
        let cmd = update(&mut model, Msg::Lobby(LobbyMsg::QueueLeave));
        assert!(matches!(model.lobby.mode, LobbyMode::Browse));
        assert!(cmd.is_some());
    }

    #[test]
    fn toggle_rated() {
        let mut model = base_model();
        let _ = update(&mut model, Msg::Connect);
        assert!(model.lobby.rated);
        let _ = update(&mut model, Msg::Lobby(LobbyMsg::ToggleRated));
        assert!(!model.lobby.rated);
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
    fn max_inbound_limit_is_256() {
        assert_eq!(max_inbound_per_frame(), 256);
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
        // Move to a1 first
        let _ = update(
            &mut model,
            Msg::Board(BoardMsg::MoveCursor { dx: -4, dy: 0 }),
        );
        assert_eq!(model.board.cursor_square, Square::from_alg("a1").unwrap());
        // Try to move left from a1 (file 0) - should clamp
        let _ = update(
            &mut model,
            Msg::Board(BoardMsg::MoveCursor { dx: -1, dy: 0 }),
        );
        assert_eq!(model.board.cursor_square, Square::from_alg("a1").unwrap());
    }

    #[test]
    fn board_cursor_jump() {
        let mut model = base_model();
        let _ = update(&mut model, Msg::Connect);
        let _ = update(
            &mut model,
            Msg::Board(BoardMsg::JumpCursor { dx: 4, dy: 0 }),
        );
        assert_eq!(model.board.cursor_square, Square::from_alg("h1").unwrap());
    }

    #[test]
    fn board_select_and_enter() {
        let mut model = base_model();
        let _ = update(&mut model, Msg::Connect);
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
    fn connected_on_lobby_sends_auth_with_username() {
        let mut model = base_model();
        // Override username to simulate --username alice.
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
    fn lobby_cycles_through_all_four_items() {
        let mut model = base_model();
        model.screen = Screen::Lobby;
        model.conn = crate::model::ConnStatus::Online {
            username: "alice".into(),
            rating: 1200,
        };
        assert_eq!(model.lobby.selected, crate::model::LobbyItem::QuickMatch);

        let _ = update(&mut model, Msg::Lobby(crate::message::LobbyMsg::SelectNext));
        assert_eq!(model.lobby.selected, crate::model::LobbyItem::PlayVsLegend);
        let _ = update(&mut model, Msg::Lobby(crate::message::LobbyMsg::SelectNext));
        assert_eq!(
            model.lobby.selected,
            crate::model::LobbyItem::CreateFriendRoom
        );
        let _ = update(&mut model, Msg::Lobby(crate::message::LobbyMsg::SelectNext));
        assert_eq!(
            model.lobby.selected,
            crate::model::LobbyItem::JoinFriendRoom
        );
        // Wrap around.
        let _ = update(&mut model, Msg::Lobby(crate::message::LobbyMsg::SelectNext));
        assert_eq!(model.lobby.selected, crate::model::LobbyItem::QuickMatch);
    }

    #[test]
    fn lobby_enter_on_join_friend_room_opens_input() {
        use crossterm::event::{KeyCode, KeyEventKind, KeyModifiers};

        let mut model = base_model();
        model.screen = Screen::Lobby;
        model.conn = crate::model::ConnStatus::Online {
            username: "alice".into(),
            rating: 1200,
        };
        model.lobby.selected = crate::model::LobbyItem::JoinFriendRoom;

        let event = crossterm::event::Event::Key(crossterm::event::KeyEvent {
            code: KeyCode::Enter,
            modifiers: KeyModifiers::NONE,
            kind: KeyEventKind::Press,
            state: crossterm::event::KeyEventState::NONE,
        });
        let _ = update(&mut model, Msg::Input(event));
        assert!(matches!(
            model.lobby.mode,
            LobbyMode::FriendRoomJoin { ref input, .. } if input.is_empty()
        ));
    }

    #[test]
    fn lobby_join_code_accepts_alphanumeric_and_submits() {
        use crossterm::event::{KeyCode, KeyEventKind, KeyModifiers};

        let mut model = base_model();
        model.screen = Screen::Lobby;
        model.conn = crate::model::ConnStatus::Online {
            username: "alice".into(),
            rating: 1200,
        };
        model.lobby.selected = crate::model::LobbyItem::JoinFriendRoom;

        // Open join-code input mode.
        let open = crossterm::event::Event::Key(crossterm::event::KeyEvent {
            code: KeyCode::Enter,
            modifiers: KeyModifiers::NONE,
            kind: KeyEventKind::Press,
            state: crossterm::event::KeyEventState::NONE,
        });
        let _ = update(&mut model, Msg::Input(open));
        assert!(matches!(
            model.lobby.mode,
            LobbyMode::FriendRoomJoin { ref input, .. } if input.is_empty()
        ));

        // Type "328g7m" — should be uppercased and capped at 6 chars.
        for c in "328g7m".chars() {
            let ev = crossterm::event::Event::Key(crossterm::event::KeyEvent {
                code: KeyCode::Char(c),
                modifiers: KeyModifiers::NONE,
                kind: KeyEventKind::Press,
                state: crossterm::event::KeyEventState::NONE,
            });
            let _ = update(&mut model, Msg::Input(ev));
        }
        assert!(matches!(
            model.lobby.mode,
            LobbyMode::FriendRoomJoin { ref input, .. } if input == "328G7M"
        ));

        // Enter submits the join command.
        let submit = crossterm::event::Event::Key(crossterm::event::KeyEvent {
            code: KeyCode::Enter,
            modifiers: KeyModifiers::NONE,
            kind: KeyEventKind::Press,
            state: crossterm::event::KeyEventState::NONE,
        });
        let cmd = update(&mut model, Msg::Input(submit));
        match cmd {
            Some(crate::command::Cmd::Send(crate::protocol::ClientMsg::JoinFriendRoom(
                crate::protocol::JoinFriendRoom { code },
            ))) => assert_eq!(code, "328G7M"),
            other => panic!("expected JoinFriendRoom command, got {other:?}"),
        }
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
        assert_eq!(model.lobby.rating, 0);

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
        assert_eq!(model.lobby.rating, 1200);
        assert_eq!(model.lobby.wld(), "5W 3L 2D");
    }

    #[test]
    fn offline_bot_two_turn_loop() {
        use crate::chess::board::Color;
        use crate::chess::board::Square;

        // Set up an offline model playing White vs Black bot.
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
        // Pre-compute a bot move and feed it through the channel so the tick
        // picks it up via try_recv (non-blocking bot path).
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

        // Board changed, history recorded, turn flipped back to White.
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
        // Clocks never go negative.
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
        // Black's piece position on rank 7 or 8 should have changed.
        let black_on_back_rank = 8usize;
        let board_after = crate::chess::board::parse_fen(&model.board.fen).unwrap();
        let black_pieces_on_78: usize = (0..16)
            .map(|sq| board_after.piece_at(crate::chess::board::Square(sq)))
            .filter(|p| matches!(p, Some(p) if p.color == crate::chess::board::Color::Black))
            .count();
        assert!(
            black_pieces_on_78 < black_on_back_rank,
            "black should have moved a piece off the back rank: {} pieces remain",
            black_pieces_on_78
        );

        // ---- Turn 3: White plays again, then bot responds ----
        model.board.side_to_move = Color::White;
        let from2 = Square::from_alg("e2").unwrap();
        let to2 = Square::from_alg("e4").unwrap();
        apply_offline_move(&mut model, from2, to2, None);

        assert_eq!(
            model.board.side_to_move,
            Color::Black,
            "side_to_move should flip to Black after second White move"
        );
        assert_eq!(
            model.board.move_history.len(),
            history_before + 2,
            "history should record both White moves"
        );
        assert_eq!(
            model.board.move_history.last().map(String::as_str),
            Some("e4"),
            "second White move should be recorded in SAN"
        );

        model.board.bot_thinking = true;
        // Pre-compute a bot move and feed it through the channel (non-blocking bot path).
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
        let fen_before_2 = model.board.fen.clone();
        update(&mut model, Msg::Tick);

        assert_ne!(
            model.board.fen, fen_before_2,
            "board should change after second bot move"
        );
        assert_eq!(
            model.board.side_to_move,
            Color::White,
            "side_to_move should flip back to White after second bot move"
        );
        assert_eq!(
            model.board.move_history.len(),
            history_before + 3,
            "history should record third move"
        );
    }

    #[test]
    fn idle_tick_does_not_spawn_anim_events() {
        use crate::chess::board::Color;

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
        // White to move (not the bot), so no bot search spawns.
        let seconds_before = (
            model.board.clocks_white_ms / 1000,
            model.board.clocks_black_ms / 1000,
        );

        // 50 idle ticks: no user input, no animation, no clock second boundary
        // crossed within the first few ticks (clocks start at 180s).
        let mut anim_event_count = 0usize;
        for _ in 0..50 {
            update(&mut model, Msg::Tick);
            anim_event_count += model.board.anim_events.len();
            model.board.anim_events.clear();
        }
        assert_eq!(
            anim_event_count, 0,
            "idle ticks must not produce spurious anim events"
        );
        // Clock seconds should not change on the first tick (180s → 179.75s,
        // both /1000 == 180).
        let seconds_after = (
            model.board.clocks_white_ms / 1000,
            model.board.clocks_black_ms / 1000,
        );
        assert_eq!(
            seconds_before, seconds_after,
            "clock seconds unchanged after one tick when no boundary crossed"
        );
    }
}
