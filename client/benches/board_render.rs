//! Benchmark for board rendering performance. Target: < 4 ms per redraw.
//! Run with: cargo bench --bench board_render

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use std::time::Instant;
use termchess::config::{ColorChoice, Config, PieceStyle, UrlSource};
use termchess::model::{Model, Screen};
use termchess::ui::board::BoardWidget;
use termchess::ui::theme::UiPalette;

#[test]
fn bench_board_render() {
    let config = Config {
        server_url: "ws://127.0.0.1:8080/ws".into(),
        username: String::new(),
        url_source: UrlSource::Default,
        ascii: false,
        color: ColorChoice::Auto,
        piece_style: PieceStyle::Unicode,
        version: "0.1.0".into(),
        manual_connect: false,
        offline: false,
        reduced_motion: false,
        no_splash: false,
        engine: None,
    };
    let mut model = Model::new(config);
    model.screen = Screen::Match;
    model.board.fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".to_string();
    let theme = UiPalette::color();

    let mut times = Vec::new();
    for _ in 0..1000 {
        let start = Instant::now();
        let rect = Rect {
            x: 0,
            y: 0,
            width: 80,
            height: 24,
        };
        let mut buf = Buffer::empty(rect);
        BoardWidget::render(&mut buf, rect, &model, &theme);
        times.push(start.elapsed());
    }

    let max_ns = times.iter().map(|t| t.as_nanos()).max().unwrap();
    let avg_ns = times.iter().map(|t| t.as_nanos()).sum::<u128>() / times.len() as u128;
    println!(
        "board_render: avg {} ns ({} ms), max {} ns ({} ms)",
        avg_ns,
        avg_ns / 1_000_000,
        max_ns,
        max_ns / 1_000_000
    );
    assert!(
        max_ns < 4_000_000,
        "board render exceeded 4 ms: {} ns",
        max_ns
    );
}
