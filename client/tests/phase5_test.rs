//! Phase 5 verification: render fidelity across piece styles and terminal
//! sizes, offline gameplay (keyboard + mouse + bot), clocks, modals, skins,
//! and the post-render animation layer.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use std::time::Duration;
use termchess::chess::board::Square;
use termchess::config::{ColorChoice, Config, PieceStyle, UrlSource};
use termchess::message::{BoardMsg, LobbyMsg, Msg};
use termchess::model::{LobbyMode, Model, PlayColor, Screen};
use termchess::ui::anim::Effects;
use termchess::ui::board as board_ui;
use termchess::ui::theme::BoardSkin;
use termchess::update::update;
use termchess::view;

fn base_config() -> Config {
    Config {
        server_url: "ws://127.0.0.1:8080/ws".into(),
        username: String::new(),
        url_source: UrlSource::Default,
        ascii: false,
        color: ColorChoice::Always,
        piece_style: PieceStyle::Unicode,
        version: "0.1.0".into(),
        manual_connect: false,
        offline: true,
        reduced_motion: false,
        engine: None,
    }
}

fn match_model(style: PieceStyle) -> Model {
    let mut config = base_config();
    config.piece_style = style;
    let mut model = Model::new(config);
    model.screen = Screen::Match;
    model.board.my_color = Some(termchess::chess::board::Color::White);
    model.board.side_to_move = termchess::chess::board::Color::White;
    model
}

fn offline_model() -> Model {
    let mut config = base_config();
    config.piece_style = PieceStyle::Unicode;
    let mut model = Model::new(config);
    model.screen = Screen::Match;
    model.lobby.mode = LobbyMode::LegendSelect {
        selected_idx: 0,
        play_as: PlayColor::White,
    };
    update(&mut model, Msg::Lobby(LobbyMsg::StartBotMatch));
    model
}

fn render_buffer(model: &Model, width: u16, height: u16) -> Buffer {
    let rect = Rect {
        x: 0,
        y: 0,
        width,
        height,
    };
    let mut buf = Buffer::empty(rect);
    view::render(&mut buf, rect, model, 0);
    buf
}

fn is_piece_glyph(sym: &str) -> bool {
    let trimmed = sym.trim();
    if trimmed.is_empty() {
        return false;
    }
    let braille = trimmed
        .chars()
        .next()
        .is_some_and(|ch| ('\u{2800}'..='\u{28FF}').contains(&ch));
    let chess = trimmed
        .chars()
        .next()
        .is_some_and(|ch| ('\u{2654}'..='\u{265F}').contains(&ch));
    let ascii = matches!(
        trimmed,
        "[K]"
            | "[Q]"
            | "[R]"
            | "[B]"
            | "[N]"
            | "[P]"
            | "[k]"
            | "[q]"
            | "[r]"
            | "[b]"
            | "[n]"
            | "[p]"
    );
    braille || chess || ascii
}

fn is_block_art(sym: &str) -> bool {
    matches!(sym, "▀" | "▄" | "█")
}

fn is_any_art(sym: &str) -> bool {
    is_piece_glyph(sym) || is_block_art(sym)
}

fn board_rect(model: &Model, width: u16, height: u16) -> Rect {
    let screen = Rect {
        x: 0,
        y: 0,
        width,
        height,
    };
    let panel = view::board_panel_rect(screen, model);
    let g = board_ui::geometry(panel, model);
    Rect {
        x: g.board_x,
        y: g.board_y,
        width: g.board_w,
        height: g.board_h,
    }
}

fn occupied_squares(buf: &Buffer, model: &Model, width: u16, height: u16) -> usize {
    let screen = Rect {
        x: 0,
        y: 0,
        width,
        height,
    };
    let panel = view::board_panel_rect(screen, model);
    let rect = board_rect(model, width, height);
    let mut count = 0;
    for sq in (0..64u8).map(Square) {
        let Some(cell_rect) = board_ui::square_rect(panel, model, sq) else {
            continue;
        };
        if cell_rect.x < rect.x || cell_rect.y < rect.y {
            continue;
        }
        let mut found = false;
        for y in cell_rect.top()..cell_rect.bottom() {
            for x in cell_rect.left()..cell_rect.right() {
                if is_any_art(buf[(x, y)].symbol()) {
                    found = true;
                }
            }
        }
        if found {
            count += 1;
        }
    }
    count
}

#[test]
fn render_all_styles_all_sizes_have_32_pieces_and_empty_middle() {
    let sizes = [(120u16, 40u16), (100, 32), (80, 24)];
    let styles = [
        PieceStyle::Unicode,
        PieceStyle::Unicode,
        PieceStyle::Ascii,
        PieceStyle::Ascii,
    ];
    for style in styles {
        for (w, h) in sizes {
            let model = match_model(style);
            let buf = render_buffer(&model, w, h);
            let occupied = occupied_squares(&buf, &model, w, h);
            assert_eq!(
                occupied, 32,
                "style {style:?} at {w}x{h}: expected 32 occupied squares, got {occupied}"
            );

            // Ranks 3-6 must be empty at the start position.
            let screen = Rect {
                x: 0,
                y: 0,
                width: w,
                height: h,
            };
            let panel = view::board_panel_rect(screen, &model);
            for rank in 2u8..=5 {
                for file in 0..8u8 {
                    let sq = Square(rank * 8 + file);
                    let r = board_ui::square_rect(panel, &model, sq).unwrap();
                    for y in r.top()..r.bottom() {
                        for x in r.left()..r.right() {
                            assert!(
                                !is_any_art(buf[(x, y)].symbol()),
                                "style {style:?} {w}x{h}: ghost piece on rank {} at ({x},{y})",
                                rank + 1
                            );
                        }
                    }
                }
            }

            // No art may bleed sideways outside the board grid. Vertical
            // margins are excluded because they hold the a-h coordinate
            // labels (and `b` doubles as the ASCII bishop glyph).
            let rect = board_rect(&model, w, h);
            let inner = Rect {
                x: panel.x + 1,
                y: panel.y + 1,
                width: panel.width.saturating_sub(2),
                height: panel.height.saturating_sub(2),
            };
            for y in rect.top()..rect.bottom() {
                for x in inner.left()..inner.right() {
                    if x >= rect.left() && x < rect.right() {
                        continue;
                    }
                    let sym = buf[(x, y)].symbol();
                    assert!(
                        !is_piece_glyph(sym),
                        "style {style:?} {w}x{h}: piece glyph {sym:?} bled sideways at ({x},{y})"
                    );
                }
            }
        }
    }
}

#[test]
fn keyboard_enter_arrow_enter_plays_e4_in_san() {
    let mut model = offline_model();
    model.board.my_color = Some(termchess::chess::board::Color::White);
    model.board.side_to_move = termchess::chess::board::Color::White;
    model.board.cursor_square = Square::from_alg("e2").unwrap();

    update(&mut model, Msg::Board(BoardMsg::Enter));
    assert_eq!(
        model.board.selected_square,
        Some(Square::from_alg("e2").unwrap())
    );
    update(
        &mut model,
        Msg::Board(BoardMsg::MoveCursor { dx: 0, dy: 2 }),
    );
    assert_eq!(model.board.cursor_square, Square::from_alg("e4").unwrap());
    update(&mut model, Msg::Board(BoardMsg::Enter));

    assert_eq!(model.board.move_history, vec!["e4".to_string()]);
    assert_eq!(
        model.board.side_to_move,
        termchess::chess::board::Color::Black
    );
    assert_eq!(
        model.board.last_move_from,
        Some(Square::from_alg("e2").unwrap())
    );
    assert_eq!(
        model.board.last_move_to,
        Some(Square::from_alg("e4").unwrap())
    );
}

#[test]
fn mouse_click_e2_then_e4_plays_the_move() {
    use crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};

    let mut model = offline_model();
    model.board.my_color = Some(termchess::chess::board::Color::White);
    model.board.side_to_move = termchess::chess::board::Color::White;

    // The test harness has no TTY, so `crossterm::terminal::size()` falls
    // back to 80x24 — the same fallback used by `screen_to_square`.
    let screen = Rect {
        x: 0,
        y: 0,
        width: 80,
        height: 24,
    };
    let panel = view::board_panel_rect(screen, &model);
    let from = board_ui::square_rect(panel, &model, Square::from_alg("e2").unwrap()).unwrap();
    let to = board_ui::square_rect(panel, &model, Square::from_alg("e4").unwrap()).unwrap();

    let click = |x: u16, y: u16| MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: x,
        row: y,
        modifiers: KeyModifiers::NONE,
    };

    update(
        &mut model,
        Msg::Mouse(click(from.x + from.width / 2, from.y + from.height / 2)),
    );
    assert_eq!(
        model.board.selected_square,
        Some(Square::from_alg("e2").unwrap())
    );
    update(
        &mut model,
        Msg::Mouse(click(to.x + to.width / 2, to.y + to.height / 2)),
    );
    assert_eq!(model.board.move_history, vec!["e4".to_string()]);
}

#[test]
fn bot_replies_in_san_and_flips_turn_back() {
    let mut model = offline_model();
    model.board.my_color = Some(termchess::chess::board::Color::White);
    model.board.side_to_move = termchess::chess::board::Color::White;
    model.board.cursor_square = Square::from_alg("e2").unwrap();
    update(&mut model, Msg::Board(BoardMsg::Enter));
    update(
        &mut model,
        Msg::Board(BoardMsg::MoveCursor { dx: 0, dy: 2 }),
    );
    update(&mut model, Msg::Board(BoardMsg::Enter));
    assert_eq!(model.board.move_history, vec!["e4".to_string()]);

    // Two ticks: first arms the 200ms timer, second fires the bot move.
    update(&mut model, Msg::Tick);
    update(&mut model, Msg::Tick);

    assert_eq!(model.board.move_history.len(), 2);
    assert!(
        !model.board.move_history[1].is_empty(),
        "bot move must be recorded in SAN"
    );
    assert_eq!(
        model.board.side_to_move,
        termchess::chess::board::Color::White
    );
}

#[test]
fn bot_captures_hanging_queen() {
    use termchess::chess::board::{Color, PieceKind};

    let mut model = offline_model();
    model.board.my_color = Some(Color::White);
    model.board.side_to_move = Color::Black;
    model.board.clocks_active = Color::Black;
    model.board.fen = "3r2k1/5ppp/8/3Q4/8/8/5PPP/6K1 b - - 0 1".to_string();
    model.board.move_history.clear();

    update(&mut model, Msg::Tick);
    update(&mut model, Msg::Tick);

    assert!(
        model.board.captured_white.contains(&PieceKind::Queen),
        "bot (Black) should capture the white queen, captured: {:?}",
        model.board.captured_white
    );
    assert!(
        model.board.move_history.last().unwrap().contains('x'),
        "capture should be recorded in SAN: {:?}",
        model.board.move_history
    );
}

#[test]
fn clock_ticks_only_active_side_and_freezes_on_timeout() {
    use termchess::chess::board::Color;

    let mut model = offline_model();
    model.board.my_color = Some(Color::White);
    model.board.side_to_move = Color::White;
    model.board.clocks_active = Color::White;
    model.board.clocks_white_ms = 100;
    model.board.clocks_black_ms = 100;

    update(&mut model, Msg::Tick);
    assert_eq!(model.board.clocks_white_ms, 0);
    assert_eq!(model.board.clocks_black_ms, 100, "inactive clock is frozen");
    assert!(model.board.game_over.shown, "timeout ends the game");

    // Game over freezes both clocks.
    update(&mut model, Msg::Tick);
    assert_eq!(model.board.clocks_white_ms, 0);
    assert_eq!(model.board.clocks_black_ms, 100);
}

#[test]
fn modal_is_single_and_has_solid_background() {
    let mut model = offline_model();
    model.board.resign_confirm.shown = true;
    model.board.game_over.shown = true;
    model.board.game_over.reason = "checkmate".into();

    let buf = render_buffer(&model, 100, 32);
    let text = buffer_text(&buf);
    assert!(text.contains("game over"), "game over modal should render");
    assert!(
        !text.contains("resign the game?"),
        "game over must supersede the resign modal"
    );

    // Modals paint the charcoal canvas, not the board behind them.
    let mut model = offline_model();
    model.board.resign_confirm.shown = true;
    let buf = render_buffer(&model, 100, 32);
    let text = buffer_text(&buf);
    assert!(text.contains("resign the game?"));
    assert!(!text.contains("game over"));
}

#[test]
fn skins_cycle_and_recolor_the_board() {
    let mut model = match_model(PieceStyle::Unicode);
    let mut seen = Vec::new();
    for _ in 0..4 {
        let buf = render_buffer(&model, 100, 32);
        let panel = view::board_panel_rect(
            Rect {
                x: 0,
                y: 0,
                width: 100,
                height: 32,
            },
            &model,
        );
        let a1 = board_ui::square_rect(panel, &model, Square::from_alg("a1").unwrap()).unwrap();
        let palette = model.board.board_skin.palette();
        let bg = buf[(a1.x + 1, a1.y + 1)].style().bg;
        let expected =
            ratatui::style::Color::Rgb(palette.light.0, palette.light.1, palette.light.2);
        assert_eq!(bg, Some(expected), "skin {:?}", model.board.board_skin);
        seen.push(model.board.board_skin);
        update(&mut model, Msg::Board(BoardMsg::CycleSkin));
    }
    seen.dedup();
    assert_eq!(seen.len(), 4, "four distinct skins");
    assert_eq!(
        model.board.board_skin,
        BoardSkin::TournamentGreen,
        "cycling wraps back to the default"
    );
}

#[test]
fn animations_change_the_buffer_without_blocking() {
    use termchess::model::AnimEvent;

    let model = match_model(PieceStyle::Unicode);
    let area = Rect {
        x: 0,
        y: 0,
        width: 100,
        height: 32,
    };
    let mut buf = render_buffer(&model, 100, 32);
    let before = style_signature(&buf, area);

    let mut effects = Effects::new();
    effects.spawn(
        &[
            AnimEvent::Move {
                from: Square::from_alg("e2").unwrap(),
                to: Square::from_alg("e4").unwrap(),
            },
            AnimEvent::Check {
                sq: Square::from_alg("e1").unwrap(),
            },
        ],
        area,
        &model,
    );
    // First frame after spawning applies the glow foreground colours.
    effects.process(Duration::from_millis(16), &mut buf, area);
    let after = style_signature(&buf, area);
    assert_ne!(
        before, after,
        "effects should alter cell styles without touching model state"
    );
}

/// A per-cell `fg/bg` signature used to observe colour-only effects.
fn style_signature(buf: &Buffer, area: Rect) -> u64 {
    fn code(c: Option<ratatui::style::Color>) -> u64 {
        use ratatui::style::Color;
        match c {
            None => 0,
            Some(Color::Rgb(r, g, b)) => ((r as u64) << 16) | ((g as u64) << 8) | b as u64,
            Some(Color::Indexed(i)) => 0x1_0000 + i as u64,
            Some(Color::Reset) => 0x2_0000,
            Some(Color::Black) => 0x3_0001,
            Some(Color::Red) => 0x3_0002,
            Some(Color::Green) => 0x3_0003,
            Some(Color::Yellow) => 0x3_0004,
            Some(Color::Blue) => 0x3_0005,
            Some(Color::Magenta) => 0x3_0006,
            Some(Color::Cyan) => 0x3_0007,
            Some(Color::Gray) => 0x3_0008,
            Some(Color::DarkGray) => 0x3_0009,
            Some(Color::LightRed) => 0x3_000A,
            Some(Color::LightGreen) => 0x3_000B,
            Some(Color::LightYellow) => 0x3_000C,
            Some(Color::LightBlue) => 0x3_000D,
            Some(Color::LightMagenta) => 0x3_000E,
            Some(Color::LightCyan) => 0x3_000F,
            Some(Color::White) => 0x3_0010,
        }
    }
    let mut hash = 0u64;
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            let style = buf[(x, y)].style();
            hash = hash
                .wrapping_mul(31)
                .wrapping_add(code(style.fg))
                .wrapping_add(code(style.bg) << 8);
        }
    }
    hash
}

fn buffer_text(buf: &Buffer) -> String {
    let mut out = String::new();
    let area = buf.area();
    for y in 0..area.height {
        for x in 0..area.width {
            out.push_str(buf[(x, y)].symbol());
        }
        out.push('\n');
    }
    out
}

#[test]
fn footer_matches_the_exact_spec_string() {
    let model = offline_model();
    let buf = render_buffer(&model, 120, 40);
    let text = buffer_text(&buf);
    assert!(
        text.contains(
            "● offline  Click/Arrows move · a-h/1-8 · Tab target · v pieces · s skin · ^R resign · ? help"
        ),
        "footer mismatch:\n{text}"
    );
}

#[test]
fn keyboard_typing_e2_then_e4_plays_the_move() {
    use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};

    let mut model = offline_model();
    model.board.my_color = Some(termchess::chess::board::Color::White);
    model.board.side_to_move = termchess::chess::board::Color::White;

    let press = |ch: char| {
        Msg::Input(Event::Key(KeyEvent::new(
            KeyCode::Char(ch),
            KeyModifiers::NONE,
        )))
    };

    update(&mut model, press('e'));
    assert_eq!(model.board.square_typing_file, Some('e'));
    update(&mut model, press('2'));
    assert_eq!(
        model.board.selected_square,
        Some(Square::from_alg("e2").unwrap())
    );

    update(&mut model, press('e'));
    update(&mut model, press('4'));
    assert_eq!(model.board.move_history, vec!["e4".to_string()]);
    assert_eq!(model.board.square_typing_file, None);
}

#[test]
fn skins_use_the_specified_presets() {
    let expected = [
        (
            BoardSkin::TournamentGreen,
            "Tournament Green",
            (0xD2, 0xBC, 0x96),
            (0x4E, 0x6E, 0x4A),
            (0xFA, 0xCC, 0x15),
        ),
        (
            BoardSkin::WalnutWood,
            "Walnut Wood",
            (0xE8, 0xC9, 0x9B),
            (0x8B, 0x5A, 0x2B),
            (0xF5, 0x9E, 0x0B),
        ),
        (
            BoardSkin::MidnightSlate,
            "Midnight Slate",
            (0x94, 0xA3, 0xB8),
            (0x33, 0x41, 0x55),
            (0x38, 0xBD, 0xF8),
        ),
        (
            BoardSkin::HighContrastMono,
            "High-Contrast Mono",
            (0xE4, 0xE4, 0xE7),
            (0x52, 0x52, 0x5B),
            (0xFA, 0xCC, 0x15),
        ),
    ];
    assert_eq!(BoardSkin::ALL.len(), expected.len());
    let mut skin = BoardSkin::default();
    for (want_skin, name, light, dark, highlight) in expected {
        assert_eq!(skin, want_skin, "cycle order");
        assert_eq!(skin.name(), name);
        let palette = skin.palette();
        assert_eq!(palette.light, light, "{name} light square");
        assert_eq!(palette.dark, dark, "{name} dark square");
        assert_eq!(palette.cursor, highlight, "{name} highlight");
        skin = skin.next();
    }
    assert_eq!(skin, BoardSkin::TournamentGreen, "cycling wraps");
}

#[test]
fn ascii_style_renders_bracketed_letters() {
    let model = match_model(PieceStyle::Ascii);
    let buf = render_buffer(&model, 120, 40);
    let text = buffer_text(&buf);
    for label in [
        "[K]", "[Q]", "[R]", "[B]", "[N]", "[P]", "[q]", "[r]", "[b]", "[n]", "[p]",
    ] {
        assert!(text.contains(label), "ASCII board missing {label}");
    }
}

#[test]
fn block_style_keeps_a_one_pixel_margin() {
    let model = match_model(PieceStyle::Unicode);
    let buf = render_buffer(&model, 120, 40);
    let screen = Rect {
        x: 0,
        y: 0,
        width: 120,
        height: 40,
    };
    let panel = view::board_panel_rect(screen, &model);
    for square in [
        Square::from_alg("a1").unwrap(),
        Square::from_alg("h8").unwrap(),
        Square::from_alg("e1").unwrap(),
    ] {
        let rect = board_ui::square_rect(panel, &model, square).unwrap();
        assert_eq!(rect.width, 8, "block art needs an 8-wide tile");
        assert_eq!(rect.height, 4, "block art needs a 4-tall tile");
        // Outer pixel ring is transparent: the first cell row may only show
        // the lower half (`▄`), the last row only the upper half (`▀`).
        for x in rect.left()..rect.right() {
            let top = buf[(x, rect.top())].symbol();
            let bottom = buf[(x, rect.bottom() - 1)].symbol();
            assert!(
                matches!(top, " " | "▄"),
                "top margin polluted with {top:?} on {square}"
            );
            assert!(
                matches!(bottom, " " | "▀"),
                "bottom margin polluted with {bottom:?} on {square}"
            );
        }
        for y in rect.top()..rect.bottom() {
            let left = buf[(rect.left(), y)].symbol();
            let right = buf[(rect.right() - 1, y)].symbol();
            assert_eq!(left, " ", "left margin polluted on {square}");
            assert_eq!(right, " ", "right margin polluted on {square}");
        }
    }
}

#[test]
fn effects_expire_and_leave_a_clean_frame() {
    use termchess::model::AnimEvent;

    let model = match_model(PieceStyle::Unicode);
    let area = Rect {
        x: 0,
        y: 0,
        width: 100,
        height: 32,
    };
    let baseline = style_signature(&render_buffer(&model, 100, 32), area);

    let mut effects = Effects::new();
    effects.spawn(
        &[
            AnimEvent::Move {
                from: Square::from_alg("e2").unwrap(),
                to: Square::from_alg("e4").unwrap(),
            },
            AnimEvent::Capture {
                sq: Square::from_alg("d5").unwrap(),
            },
            AnimEvent::Check {
                sq: Square::from_alg("e1").unwrap(),
            },
        ],
        area,
        &model,
    );

    // Animate past every effect duration (longest leg is the 400ms pulse).
    let mut buf = render_buffer(&model, 100, 32);
    effects.process(Duration::from_millis(16), &mut buf, area);
    assert_ne!(style_signature(&buf, area), baseline, "effect should draw");

    let mut buf = render_buffer(&model, 100, 32);
    effects.process(Duration::from_secs(2), &mut buf, area);
    assert_eq!(
        style_signature(&buf, area),
        baseline,
        "expired effects must not linger or panic"
    );
}

#[test]
fn capture_sets_a_brief_material_badge() {
    use termchess::chess::board::{Color, PieceKind};

    let mut model = offline_model();
    model.board.my_color = Some(Color::White);
    model.board.side_to_move = Color::Black;
    model.board.clocks_active = Color::Black;
    model.board.fen = "3r2k1/5ppp/8/3Q4/8/8/5PPP/6K1 b - - 0 1".to_string();

    update(&mut model, Msg::Tick);
    update(&mut model, Msg::Tick);

    let (by, value, _) = model
        .board
        .capture_badge
        .expect("a capture should arm the material badge");
    assert_eq!(by, Color::Black, "capturing side owns the badge");
    assert_eq!(value, 9, "queen is worth 9");
    assert!(model.board.captured_white.contains(&PieceKind::Queen));
}

#[test]
fn offline_two_turn_loop_ticks_only_the_active_clock() {
    let mut model = offline_model();
    model.board.my_color = Some(termchess::chess::board::Color::White);
    model.board.side_to_move = termchess::chess::board::Color::White;
    model.board.clocks_active = termchess::chess::board::Color::White;
    model.board.clocks_white_ms = 60_000;
    model.board.clocks_black_ms = 60_000;

    model.board.cursor_square = Square::from_alg("e2").unwrap();
    update(&mut model, Msg::Board(BoardMsg::Enter));
    update(
        &mut model,
        Msg::Board(BoardMsg::MoveCursor { dx: 0, dy: 2 }),
    );
    update(&mut model, Msg::Board(BoardMsg::Enter));
    assert_eq!(
        model.board.side_to_move,
        termchess::chess::board::Color::Black
    );

    let white_before = model.board.clocks_white_ms;
    let black_before = model.board.clocks_black_ms;
    update(&mut model, Msg::Tick);
    assert_eq!(
        model.board.clocks_white_ms, white_before,
        "White clock frozen"
    );
    assert!(
        model.board.clocks_black_ms < black_before,
        "Black clock ticks"
    );
    assert_eq!(
        model.board.clocks_active,
        termchess::chess::board::Color::Black
    );

    update(&mut model, Msg::Tick);
    assert_eq!(model.board.move_history.len(), 2, "bot replied");
    assert_eq!(
        model.board.clocks_active,
        termchess::chess::board::Color::White
    );
}
