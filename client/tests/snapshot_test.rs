//! Snapshot tests: render every screen to a `ratatui::Buffer` at 100×30 and
//! 60×20 and assert key content is present. No terminal is touched.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use termchess::config::{ColorChoice, Config, UrlSource};
use termchess::message::{LobbyMsg, Msg};
use termchess::model::Model;
use termchess::update::update;
use termchess::view;

fn base_config() -> Config {
    Config {
        server_url: "ws://127.0.0.1:8080/ws".into(),
        url_source: UrlSource::Default,
        ascii: false,
        color: ColorChoice::Auto,
        version: "0.1.0".into(),
    }
}

fn render_at(model: &Model, width: u16, height: u16, tick: u64) -> Buffer {
    let rect = Rect {
        x: 0,
        y: 0,
        width,
        height,
    };
    let mut buf = Buffer::empty(rect);
    view::render(&mut buf, rect, model, tick);
    buf
}

fn buf_text(buf: &Buffer) -> String {
    let mut out = String::new();
    let area = buf.area();
    for y in 0..area.height {
        for x in 0..area.width {
            let cell = &buf[(x, y)];
            if cell.symbol() != " " {
                out.push_str(cell.symbol());
            }
        }
        out.push('\n');
    }
    out
}

fn connect_model() -> Model {
    Model::new(base_config())
}

fn lobby_model() -> Model {
    let mut m = Model::new(base_config());
    update(&mut m, Msg::Connect);
    m
}

fn queued_model() -> Model {
    let mut m = lobby_model();
    update(&mut m, Msg::Lobby(LobbyMsg::QueueJoin));
    m
}

fn error_model() -> Model {
    let mut m = lobby_model();
    update(&mut m, Msg::Error("server error".into()));
    m
}

#[test]
fn snapshot_connect_100x30() {
    let m = connect_model();
    let buf = render_at(&m, 100, 30, 0);
    let text = buf_text(&buf);
    assert!(text.contains("connect"), "connect title missing");
    assert!(text.contains("127.0.0.1"), "url missing");
}

#[test]
fn snapshot_connect_60x20() {
    let m = connect_model();
    let buf = render_at(&m, 60, 20, 0);
    let text = buf_text(&buf);
    assert!(text.contains("connect"));
    assert!(text.contains("127.0.0.1"));
}

#[test]
fn snapshot_lobby_idle_100x30() {
    let m = lobby_model();
    let buf = render_at(&m, 100, 30, 0);
    let text = buf_text(&buf);
    assert!(text.contains("lobby"));
    assert!(text.contains("guest"));
}

#[test]
fn snapshot_lobby_idle_60x20() {
    let m = lobby_model();
    let buf = render_at(&m, 60, 20, 0);
    let text = buf_text(&buf);
    assert!(text.contains("lobby"));
}

#[test]
fn snapshot_lobby_queued_100x30() {
    let m = queued_model();
    let buf = render_at(&m, 100, 30, 0);
    let text = buf_text(&buf);
    assert!(text.contains("queueing") || text.contains("queue"));
}

#[test]
fn snapshot_lobby_queued_60x20() {
    let m = queued_model();
    let buf = render_at(&m, 60, 20, 0);
    let text = buf_text(&buf);
    assert!(text.contains("queue") || text.contains("queueing"));
}

#[test]
fn snapshot_lobby_error_100x30() {
    let m = error_model();
    let buf = render_at(&m, 100, 30, 0);
    let text = buf_text(&buf);
    assert!(text.contains("error"));
}

#[test]
fn snapshot_lobby_error_60x20() {
    let m = error_model();
    let buf = render_at(&m, 60, 20, 0);
    let text = buf_text(&buf);
    assert!(text.contains("error"));
}
