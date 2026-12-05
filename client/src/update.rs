// Pure Elm-style update: `update(model, msg) -> (Model, Option<Cmd>)`.
// Zero IO, no tokio, no std::net, no std::fs.

use crate::chess::board::{Color, PieceKind, Square};
use crate::chess::input::{parse_input, MoveCandidate};
use crate::command::Cmd;
use crate::message::{BoardMsg, LobbyMsg, Msg, PromoPiece};
use crate::model::{
    ChatMessage, ConnState, FocusMode, FriendRoom, GameOverModel, LobbyItem, Mode, Model, Screen,
};
use crate::protocol::{ClientMsg, QueueLeave};
use crossterm::event::Event;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const TICK_MS: u64 = 250;
const ERROR_FLASH_MS: u64 = 600;
const MAX_INBOUND_PER_FRAME: usize = 256;
const BOT_THINK_MS: u64 = 300;
const CLOCK_TIMEOUT_MS: i32 = 0;

/// Apply a message to the model, returning the next model and an optional
/// command for the runtime to execute.
pub fn update(model: &mut Model, msg: Msg) -> Option<Cmd> {
    match msg {
        Msg::Tick => {
            if model.lobby.queued {
                if let Some(start) = model.lobby.queue_start {
                    model.lobby.queue_elapsed_ms = start.elapsed().as_millis() as u64;
                }
            }
            if let Some(remaining) = model.lobby.retry_countdown_ms {
                model.lobby.retry_countdown_ms = Some(remaining.saturating_sub(TICK_MS));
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
            // Local clock tick: only decrement the active side's clock, clamp at 0.
            if model.screen == Screen::Match && !model.board.game_over.shown {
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
            // Offline bot move: when it is the bot's turn, start a thinking
            // timer, then apply the bot's move when it expires. side_to_move
            // is the single source of truth: if it equals the bot's color, it
            // is the bot's turn.
            if model.config.offline
                && model.board.local_bot_active
                && model.screen == Screen::Match
                && !model.board.game_over.shown
            {
                let bot_color = match model.board.my_color {
                    Some(Color::White) => Color::Black,
                    _ => Color::White,
                };
                if model.board.side_to_move == bot_color {
                    // Bot's turn: start or decrement the think timer.
                    if model.board.bot_move_timer_ms.is_none() {
                        model.board.bot_move_timer_ms = Some(BOT_THINK_MS);
                        model.board.bot_thinking = true;
                    } else {
                        let remaining = model
                            .board
                            .bot_move_timer_ms
                            .unwrap()
                            .saturating_sub(TICK_MS);
                        model.board.bot_move_timer_ms = Some(remaining);
                        if remaining == 0 {
                            model.board.bot_thinking = false;
                            model.board.bot_move_timer_ms = None;
                            // Bot moves now.
                            use crate::chess::board::parse_fen;
                            let mut board = parse_fen(&model.board.fen).unwrap_or_default();
                            let mut bot = crate::chess::bot::OfflineBot::new(
                                &model.board.local_bot_legend,
                                bot_color,
                            );
                            if let Some(mv) = bot.pick_move(&board) {
                                apply_offline_move(model, mv.from, mv.to, mv.promotion, &mut board);
                            }
                        }
                    }
                } else if model.board.bot_move_timer_ms.is_some() {
                    // Reset timer if it's no longer the bot's turn.
                    model.board.bot_move_timer_ms = None;
                    model.board.bot_thinking = false;
                }
            } else if model.board.bot_move_timer_ms.is_some() {
                model.board.bot_move_timer_ms = None;
                model.board.bot_thinking = false;
            }
            None
        }
        Msg::Render => None,
        Msg::Input(event) => {
            use crossterm::event::{KeyCode, KeyModifiers};
            // Global Ctrl+C quit on every screen and mode.
            if let Event::Key(e) = &event {
                if e.modifiers.contains(KeyModifiers::CONTROL) && e.code == KeyCode::Char('c') {
                    model.should_quit = true;
                    return None;
                }
            }
            match model.screen {
                Screen::Connect => handle_connect_input(model, event),
                Screen::Lobby => handle_lobby_input(model, event),
                Screen::Match => handle_board_input(model, event),
            }
        }
        Msg::Mouse(event) => {
            handle_mouse_input(model, event);
            None
        }
        Msg::Connect => {
            model.conn = ConnState::Connecting;
            model.screen = Screen::Lobby;
            Some(Cmd::Connect {
                url: model.config.server_url.clone(),
                config: model.config.clone(),
            })
        }
        Msg::Connected { user } => {
            model.conn = ConnState::Connected;
            model.user = user.clone();
            if let Some(u) = user {
                model.lobby.rating = u.rating;
                model.lobby.wins = u.wins;
                model.lobby.losses = u.losses;
                model.lobby.draws = u.draws;
            }
            model.lobby.disconnected = false;
            model.lobby.retry_countdown_ms = None;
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
            model.conn = ConnState::Disconnected;
            model.lobby.disconnected = true;
            None
        }
        Msg::Reconnecting {
            attempt,
            retry_in_ms,
        } => {
            model.conn = ConnState::Reconnecting {
                attempt,
                retry_in_ms,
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
            model.lobby.show_quit_confirm = false;
            None
        }
        Msg::Quit => None,
    }
}

/// Apply a move locally in offline mode: update board state, record history,
/// flip side_to_move, set last-move highlights, and track captured pieces.
fn apply_offline_move(
    model: &mut Model,
    from: Square,
    to: Square,
    promotion: Option<PieceKind>,
    board: &mut crate::chess::board::Board,
) {
    // Record captured piece before the move overwrites it.
    if let Some(captured) = board.piece_at(to) {
        match captured.color {
            Color::White => model.board.captured_white.push(captured.kind),
            Color::Black => model.board.captured_black.push(captured.kind),
        }
    }
    if let Some(next) = board.apply_move(from, to, promotion) {
        let san = format!("{}{}", from.to_alg(), to.to_alg());
        model.board.move_history.push(san);
        model.board.fen = next.to_simple_fen();
        model.board.last_move_from = Some(from);
        model.board.last_move_to = Some(to);
        // Flash the move for animation.
        model.board.move_flash_from = Some(from);
        model.board.move_flash_to = Some(to);
        model.board.move_flash_at = Some(std::time::Instant::now());
        // Flip side_to_move explicitly based on current value.
        model.board.side_to_move = match model.board.side_to_move {
            Color::White => Color::Black,
            Color::Black => Color::White,
        };
        // Keep clocks_active in sync with side_to_move so the correct clock ticks.
        model.board.clocks_active = model.board.side_to_move;
        model.board.in_check = false;
        model.board.selected_square = None;
        model.board.legal_targets.clear();
        model.board.pending_move = None;
    }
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
        let legend_picker_open = model.lobby.legend_picker_open;
        let selected = model.lobby.selected;
        let queued = model.lobby.queued;
        let join_input = model.lobby.join_input;

        // Join-code text input takes absolute priority over shortcuts so that
        // typing any alphanumeric character never triggers a lobby shortcut.
        if join_input {
            match e.code {
                KeyCode::Char(c) if c.is_ascii_alphanumeric() => {
                    if model.lobby.join_code.len() < 6 {
                        model.lobby.join_code.push(c.to_ascii_uppercase());
                    }
                    return None;
                }
                KeyCode::Backspace => {
                    model.lobby.join_code.pop();
                    return None;
                }
                KeyCode::Enter => {
                    let code = model.lobby.join_code.clone();
                    return Some(Cmd::Send(crate::protocol::ClientMsg::JoinFriendRoom(
                        crate::protocol::JoinFriendRoom { code },
                    )));
                }
                KeyCode::Esc => {
                    model.lobby.join_input = false;
                    model.mode = Mode::Normal;
                    return None;
                }
                _ => return None,
            }
        }

        // Legend picker takes priority when open.
        if legend_picker_open {
            match e.code {
                KeyCode::Char('j') | KeyCode::Down => {
                    return crate::update::update(model, Msg::Lobby(LobbyMsg::LegendNext));
                }
                KeyCode::Char('k') | KeyCode::Up => {
                    return crate::update::update(model, Msg::Lobby(LobbyMsg::LegendPrev));
                }
                KeyCode::Char('h') | KeyCode::Left | KeyCode::Char('l') | KeyCode::Right => {
                    return crate::update::update(model, Msg::Lobby(LobbyMsg::ToggleLegendColor));
                }
                KeyCode::Enter => {
                    return crate::update::update(model, Msg::Lobby(LobbyMsg::StartBotMatch));
                }
                KeyCode::Esc => {
                    model.lobby.legend_picker_open = false;
                    model.mode = Mode::Normal;
                    return None;
                }
                _ => {}
            }
        }
        match e.code {
            KeyCode::Char('?') => {
                return crate::update::update(model, Msg::Lobby(LobbyMsg::ShowHelp));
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
            KeyCode::Char('c') => {
                return crate::update::update(model, Msg::Lobby(LobbyMsg::CreateFriendRoom));
            }
            KeyCode::Char('/') => {
                if selected == LobbyItem::JoinFriendRoom {
                    model.lobby.join_input = true;
                    model.mode = Mode::Insert;
                }
                return None;
            }
            KeyCode::Enter => match selected {
                LobbyItem::QuickMatch => {
                    if queued {
                        return crate::update::update(model, Msg::Lobby(LobbyMsg::QueueLeave));
                    } else {
                        return crate::update::update(model, Msg::Lobby(LobbyMsg::QueueJoin));
                    }
                }
                LobbyItem::PlayVsLegend => {
                    model.lobby.legend_picker_open = true;
                    model.lobby.legend_idx = 0;
                    return None;
                }
                LobbyItem::CreateFriendRoom => {
                    return crate::update::update(model, Msg::Lobby(LobbyMsg::CreateFriendRoom));
                }
                LobbyItem::JoinFriendRoom => {
                    if join_input {
                        return crate::update::update(model, Msg::Lobby(LobbyMsg::JoinFriendRoom));
                    } else {
                        model.lobby.join_input = true;
                        model.mode = Mode::Insert;
                        return None;
                    }
                }
            },
            KeyCode::Esc => {
                model.lobby.error = None;
                model.lobby.error_at = None;
                if join_input {
                    model.lobby.join_input = false;
                    model.mode = Mode::Normal;
                } else {
                    model.lobby.selected = LobbyItem::QuickMatch;
                }
                return None;
            }
            _ => {}
        }
    }
    // Text input while in join-code mode (fallback for non-key events).
    if model.lobby.join_input {
        if let Event::Key(e) = event {
            if e.kind == KeyEventKind::Press && e.modifiers.is_empty() {
                if let KeyCode::Char(c) = e.code {
                    if c.is_ascii_alphanumeric() && model.lobby.join_code.len() < 6 {
                        model.lobby.join_code.push(c.to_ascii_uppercase());
                    }
                    return None;
                }
                if let KeyCode::Backspace = e.code {
                    model.lobby.join_code.pop();
                    return None;
                }
            }
        }
    }
    None
}

fn handle_board_input(model: &mut Model, event: crossterm::event::Event) -> Option<Cmd> {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    if let Event::Key(KeyEvent {
        code, modifiers, ..
    }) = event
    {
        if modifiers.contains(KeyModifiers::CONTROL) {
            if code == KeyCode::Char('r') && !model.board.game_over.shown {
                return crate::update::update_board(model, BoardMsg::Resign);
            }
            return None;
        }
        let b = &model.board;
        let focus = b.focus;
        let game_over = b.game_over.shown;
        let _ = b;

        match code {
            KeyCode::Char('?') => {
                return crate::update::update(model, Msg::HelpToggle);
            }
            KeyCode::Tab => {
                return crate::update::update_board(model, BoardMsg::ToggleFocus);
            }
            KeyCode::Char(':') => {
                if !game_over && !matches!(model.conn, ConnState::Reconnecting { .. }) {
                    return crate::update::update_board(model, BoardMsg::CommandOpen);
                }
            }
            KeyCode::Char('q') => {
                // q is reserved for square typing; use Ctrl+R to resign instead.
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
                // Cursor movement: arrow keys only (h/l are files for square typing).
                KeyCode::Left => {
                    return crate::update::update_board(
                        model,
                        BoardMsg::MoveCursor { dx: -1, dy: 0 },
                    );
                }
                KeyCode::Down => {
                    return crate::update::update_board(
                        model,
                        BoardMsg::MoveCursor { dx: 0, dy: 1 },
                    );
                }
                KeyCode::Up => {
                    return crate::update::update_board(
                        model,
                        BoardMsg::MoveCursor { dx: 0, dy: -1 },
                    );
                }
                KeyCode::Right => {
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
                        BoardMsg::JumpCursor { dx: 0, dy: 4 },
                    );
                }
                KeyCode::Char('U') => {
                    return crate::update::update_board(
                        model,
                        BoardMsg::JumpCursor { dx: 0, dy: -4 },
                    );
                }
                KeyCode::Char('L') => {
                    return crate::update::update_board(
                        model,
                        BoardMsg::JumpCursor { dx: 4, dy: 0 },
                    );
                }
                KeyCode::Char('f') => {
                    return crate::update::update_board(model, BoardMsg::Flip);
                }
                KeyCode::Char('v') => {
                    return crate::update::update_board(model, BoardMsg::CyclePieceStyle);
                }
                KeyCode::Tab => {
                    return crate::update::update_board(model, BoardMsg::CycleTarget);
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
                            _ => None,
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
    } else {
        None
    }
}

/// Handle mouse click events for board and lobby interactions.
fn handle_mouse_input(model: &mut Model, event: crossterm::event::MouseEvent) {
    use crossterm::event::{MouseButton, MouseEventKind};

    if event.kind != MouseEventKind::Down(MouseButton::Left) {
        return;
    }

    let col = event.column;
    let row = event.row;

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

/// Compute board geometry from terminal size and map screen coordinates to a square.
/// Uses the same cell geometry logic as board.rs::pick_cell_geometry.
fn screen_to_square(_model: &Model, col: u16, row: u16) -> Option<Square> {
    let (term_cols, term_rows) = crossterm::terminal::size().unwrap_or((80, 24));

    // Board panel is left 60% of the match screen area.
    let panel_width = (term_cols as f32 * 0.6) as u16;
    let (cell_w, cell_h) = if panel_width >= 8 * 8 + 4 {
        (8u16, 4u16)
    } else if panel_width >= 8 * 6 + 4 {
        (6u16, 3u16)
    } else {
        (4u16, 2u16)
    };

    let board_w = 8 * cell_w;
    let board_h = 8 * cell_h;
    let board_x = panel_width.saturating_sub(board_w + 4) / 2;
    let board_y = term_rows.saturating_sub(board_h + 4) / 2;

    if col < board_x || col >= board_x + board_w || row < board_y || row >= board_y + board_h {
        return None;
    }

    let file = (col - board_x) / cell_w;
    let rank = (row - board_y) / cell_h;

    if file >= 8 || rank >= 8 {
        return None;
    }

    let sq_idx = (rank * 8 + file) as u8;
    Some(Square(sq_idx))
}

/// Handle a board square click: select/move piece or cycle selection.
fn handle_board_click(model: &mut Model, sq: Square) {
    let b = &mut model.board;

    // If it's not the player's turn in offline mode, ignore.
    if model.config.offline && b.side_to_move != b.my_color.unwrap_or(Color::White) {
        return;
    }

    let mut board = b.board();
    let my_color = b.my_color.unwrap_or(Color::White);

    // If a piece is already selected and this square is a legal target, move there.
    if let Some(from) = b.selected_square {
        if b.legal_targets.contains(&sq) {
            if model.config.offline {
                apply_offline_move(model, from, sq, None, &mut board);
            }
            return;
        }
        // Click on another of your own pieces: switch selection directly.
        if let Some(piece) = board.piece_at(sq) {
            if piece.color == my_color {
                let bot = crate::chess::bot::OfflineBot::new("tmp", my_color);
                let moves: Vec<Square> = bot
                    .legal_moves(&board)
                    .iter()
                    .filter(|m| m.from == sq)
                    .map(|m| m.to)
                    .collect();
                if !moves.is_empty() {
                    b.cursor_square = sq;
                    b.selected_square = Some(sq);
                    b.legal_targets = moves;
                    return;
                }
            }
        }
        // Click elsewhere: deselect.
        b.selected_square = None;
        b.legal_targets.clear();
        return;
    }

    // No piece selected: select this square if it has one of your pieces.
    if let Some(piece) = board.piece_at(sq) {
        if piece.color == my_color {
            let bot = crate::chess::bot::OfflineBot::new("tmp", my_color);
            let moves: Vec<Square> = bot
                .legal_moves(&board)
                .iter()
                .filter(|m| m.from == sq)
                .map(|m| m.to)
                .collect();
            if !moves.is_empty() {
                b.cursor_square = sq;
                b.selected_square = Some(sq);
                b.legal_targets = moves;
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
                model.lobby.join_input = true;
                model.mode = crate::model::Mode::Insert;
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
            model.lobby.queued = true;
            model.lobby.queue_start = Some(Instant::now());
            model.lobby.queue_elapsed_ms = 0;
            Some(Cmd::Send(ClientMsg::QueueJoin(
                crate::protocol::QueueJoin {
                    time_control: model.lobby.time_control().clone(),
                    rated: Some(model.lobby.rated),
                },
            )))
        }
        LobbyMsg::QueueLeave => {
            model.lobby.queued = false;
            model.lobby.queue_start = None;
            model.lobby.queue_elapsed_ms = 0;
            Some(Cmd::Send(ClientMsg::QueueLeave(QueueLeave)))
        }
        LobbyMsg::CreateFriendRoom => {
            let tc = model.lobby.time_control().clone();
            let code = util::friend_code();
            let share = format!(
                "Join my termchess friend room: {} ({})",
                code,
                tc.initial_ms / 60_000
            );
            model.lobby.friend_room = Some(FriendRoom {
                code: code.clone(),
                share_text: share,
                expires_at: SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_secs()
                    .saturating_add(900)
                    .to_string(),
            });
            Some(Cmd::Send(ClientMsg::CreateFriendRoom(
                crate::protocol::CreateFriendRoom {
                    time_control: tc,
                    color_pref: "random".into(),
                    rated: Some(model.lobby.rated),
                },
            )))
        }
        LobbyMsg::JoinFriendRoom => {
            let code = model.lobby.join_code.trim().to_string();
            if code.is_empty() {
                model.error = Some("enter a friend-room code".into());
                model.error_at = Some(Instant::now());
                return None;
            }
            Some(Cmd::Send(ClientMsg::JoinFriendRoom(
                crate::protocol::JoinFriendRoom { code },
            )))
        }
        LobbyMsg::EditJoinCode(text) => {
            model.lobby.join_code = text;
            None
        }
        LobbyMsg::SetLiveMatches(n) => {
            model.lobby.live_matches = n;
            None
        }
        LobbyMsg::SelectNext => {
            model.lobby.selected = model.lobby.selected.next();
            None
        }
        LobbyMsg::SelectPrev => {
            model.lobby.selected = model.lobby.selected.prev();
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
        LobbyMsg::ToggleJoinInput => {
            model.lobby.join_input = !model.lobby.join_input;
            None
        }
        LobbyMsg::ShowHelp => {
            model.show_help = !model.show_help;
            None
        }
        LobbyMsg::LegendNext => {
            let n = model
                .lobby
                .legend_idx
                .saturating_add(1)
                .rem_euclid(crate::model::LEGENDS.len());
            model.lobby.legend_idx = n;
            None
        }
        LobbyMsg::LegendPrev => {
            model.lobby.legend_idx = model.lobby.legend_idx.saturating_sub(1);
            model.lobby.legend_idx = model
                .lobby
                .legend_idx
                .rem_euclid(crate::model::LEGENDS.len());
            None
        }
        LobbyMsg::ToggleLegendColor => {
            model.lobby.legend_color = if model.lobby.legend_color == "white" {
                "black".to_string()
            } else {
                "white".to_string()
            };
            None
        }
        LobbyMsg::StartBotMatch => {
            let legend =
                crate::model::LEGENDS[model.lobby.legend_idx % crate::model::LEGENDS.len()];
            // Offline mode: start a local bot match immediately.
            if model.config.offline {
                let bot_color = if model.lobby.legend_color == "black" {
                    Color::Black
                } else {
                    Color::White
                };
                model.board.my_color = Some(match bot_color {
                    Color::White => Color::Black,
                    Color::Black => Color::White,
                });
                model.board.side_to_move = Color::White;
                model.board.clocks_active = Color::White;
                model.board.opponent_is_bot = true;
                model.board.opponent_name = legend.1.to_string();
                model.board.opponent_style = legend.2.to_string();
                model.board.local_bot_active = true;
                model.board.local_bot_legend = legend.0.to_string();
                model.board.bot_thinking = bot_color == Color::White;
                model.screen = Screen::Match;
                return None;
            }
            let tc = model.lobby.time_control().clone();
            Some(Cmd::Send(ClientMsg::CreateBotMatch(
                crate::protocol::CreateBotMatch {
                    legend_id: legend.0.to_string(),
                    time_control: tc,
                    color_pref: model.lobby.legend_color.clone(),
                    rated: Some(model.lobby.rated),
                },
            )))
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
            b.selected_square = None;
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
            let b = &mut model.board;
            if b.selected_square == Some(b.cursor_square) {
                b.selected_square = None;
                b.legal_targets.clear();
            } else {
                b.selected_square = Some(b.cursor_square);
                b.legal_targets.clear();
                // In offline mode, compute legal targets for the selected piece
                // so Enter can validate the move target.
                if model.config.offline && b.side_to_move == b.my_color.unwrap_or(Color::White) {
                    let board = b.board();
                    let my_color = b.my_color.unwrap_or(Color::White);
                    let bot = crate::chess::bot::OfflineBot::new("tmp", my_color);
                    let moves: Vec<Square> = bot
                        .legal_moves(&board)
                        .iter()
                        .filter(|m| m.from == b.cursor_square)
                        .map(|m| m.to)
                        .collect();
                    b.legal_targets = moves;
                }
            }
            None
        }
        BoardMsg::Enter => {
            let b = &mut model.board;
            // White cannot move when it's not their turn.
            if model.config.offline && b.side_to_move != b.my_color.unwrap_or(Color::White) {
                return None;
            }
            if let Some(from) = b.selected_square {
                let to = b.cursor_square;
                // Check if this is a legal target
                if b.legal_targets.contains(&to) {
                    let cand = MoveCandidate {
                        from,
                        to,
                        promotion: None,
                    };
                    if model.config.offline {
                        // Apply the move locally for offline play.
                        let mut board = b.board();
                        apply_offline_move(model, from, to, None, &mut board);
                        return None;
                    }
                    let cmd = Some(Cmd::Send(ClientMsg::MakeMove(crate::protocol::MakeMove {
                        match_id: String::new(),
                        from: from.to_alg(),
                        to: to.to_alg(),
                        promotion: None,
                    })));
                    b.selected_square = None;
                    b.legal_targets.clear();
                    b.pending_move = Some(cand);
                    cmd
                } else {
                    b.selected_square = None;
                    None
                }
            } else {
                b.selected_square = Some(b.cursor_square);
                // In offline mode, compute legal targets for the selected piece.
                if model.config.offline && b.side_to_move == b.my_color.unwrap_or(Color::White) {
                    let board = b.board();
                    let my_color = b.my_color.unwrap_or(Color::White);
                    let bot = crate::chess::bot::OfflineBot::new("tmp", my_color);
                    let moves: Vec<Square> = bot
                        .legal_moves(&board)
                        .iter()
                        .filter(|m| m.from == b.cursor_square)
                        .map(|m| m.to)
                        .collect();
                    b.legal_targets = moves;
                }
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
            let b = &mut model.board;
            let input = std::mem::take(&mut b.move_input);
            let mut board = b.board();
            match parse_input(&input, &board) {
                Ok(cand) => {
                    if model.config.offline {
                        // Block if it's not the player's turn.
                        if b.side_to_move != b.my_color.unwrap_or(Color::White) {
                            return None;
                        }
                        apply_offline_move(model, cand.from, cand.to, cand.promotion, &mut board);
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
                    b.pending_move = Some(cand);
                    cmd
                }
                Err(e) => {
                    b.error_flash = Some(e.to_string());
                    b.error_flash_at = Some(Instant::now());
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
            if model.config.offline {
                let (from, to) = {
                    let b = &mut model.board;
                    let cand = b.pending_move.take()?;
                    (cand.from, cand.to)
                };
                let mut board = model.board.board();
                apply_offline_move(model, from, to, Some(promo), &mut board);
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
            b.fen = fen;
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
            None
        }
        BoardMsg::Rematch => {
            let b = &mut model.board;
            b.game_over.shown = false;
            None
        }
        BoardMsg::LobbyFromGameOver => {
            model.board.game_over.shown = false;
            model.screen = Screen::Lobby;
            None
        }
        BoardMsg::CyclePiece(kind_char) => {
            let b = &mut model.board;
            // Block if it's not the player's turn in offline mode.
            if model.config.offline && b.side_to_move != b.my_color.unwrap_or(Color::White) {
                return None;
            }
            let board = b.board();
            let my_color = b.my_color.unwrap_or(Color::White);
            // Map char to PieceKind.
            let kind = match kind_char {
                'p' => PieceKind::Pawn,
                'n' => PieceKind::Knight,
                'b' => PieceKind::Bishop,
                'r' => PieceKind::Rook,
                'q' => PieceKind::Queen,
                'k' => PieceKind::King,
                _ => return None,
            };
            // Collect all squares of this kind belonging to the player that have legal targets.
            let mut candidates: Vec<Square> = Vec::new();
            for sq in 0..64u8 {
                let square = Square(sq);
                let piece = match board.piece_at(square) {
                    Some(p) if p.color == my_color && p.kind == kind => p,
                    _ => continue,
                };
                let _ = piece;
                candidates.push(square);
            }
            // Filter to pieces that have legal moves.
            let movable: Vec<Square> = candidates
                .into_iter()
                .filter(|sq| {
                    let moves =
                        crate::chess::bot::OfflineBot::new("tmp", my_color).legal_moves(&board);
                    moves.iter().any(|m| m.from == *sq)
                })
                .collect();
            if movable.is_empty() {
                return None;
            }
            // Cycle: find current position in movable list, or start at 0.
            let current_idx = b
                .selected_square
                .and_then(|s| movable.iter().position(|&m| m == s));
            let next_idx = match current_idx {
                Some(i) => (i + 1) % movable.len(),
                None => 0,
            };
            let next_sq = movable[next_idx];
            b.cursor_square = next_sq;
            b.selected_square = Some(next_sq);
            // Compute legal targets for this piece.
            let moves: Vec<Square> = crate::chess::bot::OfflineBot::new("tmp", my_color)
                .legal_moves(&board)
                .iter()
                .filter(|m| m.from == next_sq)
                .map(|m| m.to)
                .collect();
            b.legal_targets = moves;
            None
        }
        BoardMsg::JumpToSquare(sq) => {
            let b = &mut model.board;
            b.cursor_square = sq;
            b.square_typing_file = None;
            if model.config.offline {
                let board = b.board();
                let my_color = b.my_color.unwrap_or(Color::White);
                // If a piece is already selected and this square is a legal target, move there.
                if let Some(from) = b.selected_square {
                    if b.legal_targets.contains(&sq) {
                        let mut board = b.board();
                        apply_offline_move(model, from, sq, None, &mut board);
                        return None;
                    }
                    // Click on another of your own pieces: switch selection directly.
                    if let Some(piece) = board.piece_at(sq) {
                        if piece.color == my_color {
                            let bot = crate::chess::bot::OfflineBot::new("tmp", my_color);
                            let moves: Vec<Square> = bot
                                .legal_moves(&board)
                                .iter()
                                .filter(|m| m.from == sq)
                                .map(|m| m.to)
                                .collect();
                            if !moves.is_empty() {
                                b.selected_square = Some(sq);
                                b.legal_targets = moves;
                                return None;
                            }
                        }
                    }
                    // Deselect if clicking elsewhere.
                    b.selected_square = None;
                    b.legal_targets.clear();
                    return None;
                }
                // No piece selected: select this square if it has one of your pieces.
                if let Some(piece) = board.piece_at(sq) {
                    if piece.color == my_color {
                        let bot = crate::chess::bot::OfflineBot::new("tmp", my_color);
                        let moves: Vec<Square> = bot
                            .legal_moves(&board)
                            .iter()
                            .filter(|m| m.from == sq)
                            .map(|m| m.to)
                            .collect();
                        if !moves.is_empty() {
                            b.selected_square = Some(sq);
                            b.legal_targets = moves;
                            return None;
                        }
                    }
                }
            }
            None
        }
        BoardMsg::CycleTarget => {
            let b = &mut model.board;
            if b.selected_square.is_none() || b.legal_targets.is_empty() {
                return None;
            }
            let _from = b.selected_square.unwrap();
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
            model.lobby.queued = false;
            model.lobby.queue_start = None;
            model.user = Some(mf.you.clone());
            model.lobby.rating = mf.you.rating;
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
            b.last_move_from = Square::from_alg(&sync.last_move.from);
            b.last_move_to = Square::from_alg(&sync.last_move.to);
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
                user: Some(cb.from_username),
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
            model.lobby.friend_room = Some(FriendRoom {
                code: frc.code,
                share_text: frc.share_text,
                expires_at: frc.expires_at,
            });
            None
        }
        FriendRoomJoined(_) => None,
        MoveApplied(_) => None,
        OpponentDisconnected(_) => {
            model.lobby.disconnected = true;
            model.lobby.retry_countdown_ms = Some(30_000);
            None
        }
        OpponentReconnected(_) => {
            model.lobby.disconnected = false;
            model.lobby.retry_countdown_ms = None;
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
            model.lobby.disconnected = false;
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
            piece_style: PieceStyle::Braille,
            version: "0.1.0".into(),
            manual_connect: false,
            offline: false,
        })
    }

    #[test]
    fn connect_transitions_to_lobby() {
        let mut model = base_model();
        assert!(!model.connected());
        let _cmd = update(&mut model, Msg::Connect);
        assert_eq!(model.screen, Screen::Lobby);
        matches!(model.conn, ConnState::Connecting);
    }

    #[test]
    fn connected_updates_user_stats() {
        let mut model = base_model();
        let _ = update(&mut model, Msg::Connect);
        let _ = update(
            &mut model,
            Msg::Connected {
                user: Some(User {
                    user_id: "u1".into(),
                    username: "alice".into(),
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
        assert!(model.lobby.disconnected);
        assert!(!model.connected());
    }

    #[test]
    fn queue_toggle_and_elapsed() {
        let mut model = base_model();
        let _ = update(&mut model, Msg::Connect);
        let cmd = update(&mut model, Msg::Lobby(LobbyMsg::QueueJoin));
        assert!(model.lobby.queued);
        assert!(cmd.is_some());
        let cmd = update(&mut model, Msg::Lobby(LobbyMsg::QueueLeave));
        assert!(!model.lobby.queued);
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
        model.conn = crate::model::ConnState::Connecting;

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
        model.conn = crate::model::ConnState::Connected;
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
        model.conn = crate::model::ConnState::Connected;
        model.lobby.selected = crate::model::LobbyItem::JoinFriendRoom;

        let event = crossterm::event::Event::Key(crossterm::event::KeyEvent {
            code: KeyCode::Enter,
            modifiers: KeyModifiers::NONE,
            kind: KeyEventKind::Press,
            state: crossterm::event::KeyEventState::NONE,
        });
        let _ = update(&mut model, Msg::Input(event));
        assert!(model.lobby.join_input);
        assert_eq!(model.mode, Mode::Insert);
    }

    #[test]
    fn lobby_join_code_accepts_alphanumeric_and_submits() {
        use crossterm::event::{KeyCode, KeyEventKind, KeyModifiers};

        let mut model = base_model();
        model.screen = Screen::Lobby;
        model.conn = crate::model::ConnState::Connected;
        model.lobby.selected = crate::model::LobbyItem::JoinFriendRoom;

        // Open join-code input mode.
        let open = crossterm::event::Event::Key(crossterm::event::KeyEvent {
            code: KeyCode::Enter,
            modifiers: KeyModifiers::NONE,
            kind: KeyEventKind::Press,
            state: crossterm::event::KeyEventState::NONE,
        });
        let _ = update(&mut model, Msg::Input(open));
        assert!(model.lobby.join_input);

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
        assert_eq!(model.lobby.join_code, "328G7M");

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
        model.conn = crate::model::ConnState::Connected;
        assert!(model.user.is_none());
        assert_eq!(model.lobby.rating, 0);

        let _ = update(
            &mut model,
            Msg::ServerEvent(crate::protocol::ServerEvent::AuthOk(
                crate::protocol::AuthOk {
                    user: User {
                        user_id: "u1".into(),
                        username: "alice".into(),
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
        let mut board = model.board.board();
        apply_offline_move(&mut model, from, to, None, &mut board);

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
        assert_eq!(model.board.move_history[0], "g2g3");

        // ---- Turn 2: Black bot moves ----
        model.board.bot_move_timer_ms = Some(0);
        model.board.bot_thinking = true;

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
        assert_eq!(
            model.board.bot_move_timer_ms, None,
            "timer should be cleared after bot move"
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
        let from2 = Square::from_alg("d1").unwrap();
        let to2 = Square::from_alg("h5").unwrap();
        let mut board2 = model.board.board();
        apply_offline_move(&mut model, from2, to2, None, &mut board2);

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

        model.board.bot_move_timer_ms = Some(0);
        model.board.bot_thinking = true;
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
}
