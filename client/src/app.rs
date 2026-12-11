//! TEA runtime: wires crossterm, tokio, the websocket task and the pure
//! `update`/`view` into a dirty-only render loop with event coalescing.

use crate::command::{Cmd, Inbound};
use crate::config::Config;
use crate::message::Msg;
use crate::model::Model;
use crate::net::ws::WsClient;
use crate::ui::widgets::apply_theme;
use crate::view;
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

/// Target render interval (125 FPS ≈ 8 ms) — used while events are flowing.
const IDLE_RENDER_MS: u64 = 8;
/// Idle poll interval (100 ms ≈ 0% CPU) — used when nothing is active.
const IDLE_POLL_MS: u64 = 100;
/// Max inbound messages processed per frame.
const MAX_INBOUND_PER_FRAME: usize = 256;

pub struct App {
    config: Config,
}

impl App {
    pub fn new(config: Config) -> Self {
        Self { config }
    }

    pub async fn run(self, guard: &mut TerminalGuard) -> io::Result<()> {
        let running = guard.running();
        let terminal = guard.terminal_mut();

        let (inbound_tx, mut inbound_rx) = mpsc::unbounded_channel::<Inbound>();
        let (outbound_tx, outbound_rx) = mpsc::unbounded_channel::<Cmd>();
        let (msg_tx, mut msg_rx) = mpsc::unbounded_channel::<Msg>();

        // Spawn the WebSocket client task. It dials the server immediately and
        // sends `hello` on connect. Inbound events flow to the TEA loop via
        // `inbound_rx`; outbound commands flow via `outbound_tx`.
        let ws_client = WsClient::new(
            self.config.server_url.clone(),
            self.config.clone(),
            inbound_tx.clone(),
            outbound_rx,
        );
        let ws_running = ws_client.running();
        let _ws_handle = ws_client.spawn();

        // Input thread: blocking crossterm reads -> Msg::Input/Msg::Mouse.
        // Filter out key releases and mouse moves to avoid spurious redraws
        // and reduce channel traffic on the Match screen.
        let input_tx = msg_tx.clone();
        let input_running = Arc::new(AtomicBool::new(true));
        let ir = input_running.clone();
        thread::spawn(move || {
            while ir.load(Ordering::Relaxed) {
                if let Ok(event) = crossterm::event::read() {
                    match event {
                        crossterm::event::Event::Key(e) => {
                            if e.kind == crossterm::event::KeyEventKind::Release {
                                continue;
                            }
                            let _ = input_tx.send(Msg::Input(event));
                        }
                        crossterm::event::Event::Mouse(m) => {
                            if matches!(m.kind, crossterm::event::MouseEventKind::Moved) {
                                continue;
                            }
                            let _ = input_tx.send(Msg::Mouse(m));
                        }
                        _ => {}
                    }
                }
            }
        });

        let mut model = Model::new(self.config.clone());
        // Restore saved user preferences (skin, pieces, clock, difficulty,
        // side) so the app remembers your choices across restarts. Fails
        // silently if no prefs file exists yet.
        model.apply_prefs(&crate::config::load_prefs());
        let mut tick_count: u64 = 0;
        let mut quit = false;

        // Dirty-only rendering: only call terminal.draw() when needs_redraw.
        let mut needs_redraw = false;
        // Track clock seconds so we only redraw when a clock second boundary is
        // crossed (not on every tick).
        let mut last_clock_seconds = Some((
            model.board.clocks_white_ms / 1000,
            model.board.clocks_black_ms / 1000,
        ));

        // Wall-clock tick source: track elapsed real time between loop
        // iterations so clocks drain at true wall-clock speed, never faster.
        let mut last_tick = Instant::now();

        // Idle-timeout pacing persists across iterations: 8 ms while events
        // flow, 100 ms when idle (0% CPU, 0 idle redraws).
        let mut idle_timeout = IDLE_RENDER_MS;

        // Initial draw.
        let _ = terminal.draw(|frame| {
            let size = frame.area();
            let buf = frame.buffer_mut();
            let theme = apply_theme(model.config.color, model.config.ascii);
            view::render(buf, size, &model, &theme, tick_count);
        });

        while !quit
            && !model.should_quit
            && running.load(Ordering::Relaxed)
            && ws_running.load(Ordering::Relaxed)
        {
            let idle_sleep = tokio::time::sleep(Duration::from_millis(idle_timeout));
            tokio::select! {
                biased;
                Some(msg) = msg_rx.recv() => {
                    handle_msg(&outbound_tx, &mut model, &mut quit, msg);
                    needs_redraw = true;
                    drain_messages(&outbound_tx, &mut model, &mut msg_rx, &mut inbound_rx, &mut quit);
                    idle_timeout = IDLE_RENDER_MS;
                }
                Some(inb) = inbound_rx.recv() => {
                    let msg = match inb {
                        Inbound::Connected => Msg::Connected { user: None },
                        Inbound::Disconnected => Msg::Disconnected,
                        // Reconnecting is transient UI state; keep the
                        // connection pill minimal and do not reshuffle screens.
                        Inbound::Reconnecting { .. } => Msg::Disconnected,
                        Inbound::Event(ev) => Msg::ServerEvent(ev),
                    };
                    handle_msg(&outbound_tx, &mut model, &mut quit, msg);
                    needs_redraw = true;
                    drain_messages(&outbound_tx, &mut model, &mut msg_rx, &mut inbound_rx, &mut quit);
                    idle_timeout = IDLE_RENDER_MS;
                }
                _ = idle_sleep => {
                    // Wall-clock delta since the last tick. Never pass a
                    // hardcoded dt_ms and never deduct time during keyboard /
                    // mouse event handling — only here, on idle / poll wakeups.
                    let now = Instant::now();
                    let elapsed_ms = now.duration_since(last_tick).as_millis() as u64;
                    if elapsed_ms >= 100 {
                        last_tick = now;
                        let clamped_ms = elapsed_ms.min(250);
                        if let Some(cmd) = crate::update::update(&mut model, Msg::Tick(clamped_ms)) {
                            exec(&outbound_tx, &mut model, cmd)?;
                        }
                        if tick_should_redraw(&model, &mut last_clock_seconds) {
                            needs_redraw = true;
                        }
                    }
                    idle_timeout = IDLE_POLL_MS;
                }
                else => break,
            }

            if quit || model.should_quit {
                break;
            }

            tick_count += 1;

            if needs_redraw {
                let _ = terminal.draw(|frame| {
                    let size = frame.area();
                    let buf = frame.buffer_mut();
                    let theme = apply_theme(model.config.color, model.config.ascii);
                    view::render(buf, size, &model, &theme, tick_count);
                });
                needs_redraw = false;
            }
        }

        input_running.store(false, Ordering::Relaxed);
        Ok(())
    }
}

/// Apply a single inbound message to the model, executing any command it
/// produces. Input filtering (key `Press` only, mouse clicks only) happens in
/// the input thread, so every message that reaches here is worth processing.
fn handle_msg(
    outbound_tx: &mpsc::UnboundedSender<Cmd>,
    model: &mut Model,
    quit: &mut bool,
    msg: Msg,
) {
    if matches!(msg, Msg::Quit) {
        *quit = true;
        return;
    }
    if let Some(cmd) = crate::update::update(model, msg) {
        let _ = exec(outbound_tx, model, cmd);
    }
}

/// Drain every message still queued on the input and inbound channels, applying
/// each to the model, so the loop renders once per wake-up instead of once per
/// event. Bounded per wake-up so a flood of events cannot starve the draw.
fn drain_messages(
    outbound_tx: &mpsc::UnboundedSender<Cmd>,
    model: &mut Model,
    msg_rx: &mut mpsc::UnboundedReceiver<Msg>,
    inbound_rx: &mut mpsc::UnboundedReceiver<Inbound>,
    quit: &mut bool,
) {
    let mut drained = 0usize;
    while drained < MAX_INBOUND_PER_FRAME {
        let mut progressed = false;
        if let Ok(more) = msg_rx.try_recv() {
            progressed = true;
            drained += 1;
            handle_msg(outbound_tx, model, quit, more);
            if *quit {
                return;
            }
        }
        if *quit {
            return;
        }
        if let Ok(inb) = inbound_rx.try_recv() {
            progressed = true;
            drained += 1;
            let msg = match inb {
                Inbound::Connected => Msg::Connected { user: None },
                Inbound::Disconnected => Msg::Disconnected,
                Inbound::Reconnecting { .. } => Msg::Disconnected,
                Inbound::Event(ev) => Msg::ServerEvent(ev),
            };
            handle_msg(outbound_tx, model, quit, msg);
        }
        if !progressed {
            break;
        }
    }
}

/// Return true when a clock tick requires a redraw: a displayed clock second
/// (`white_ms / 1000` or `black_ms / 1000`) actually changed. Returns false
/// when the screen is truly idle so the poll can back off to 100 ms.
fn tick_should_redraw(model: &Model, last_clock_seconds: &mut Option<(i32, i32)>) -> bool {
    let seconds = (
        model.board.clocks_white_ms / 1000,
        model.board.clocks_black_ms / 1000,
    );
    if *last_clock_seconds != Some(seconds) {
        *last_clock_seconds = Some(seconds);
        return true;
    }
    false
}

fn exec(tx: &mpsc::UnboundedSender<Cmd>, _model: &mut Model, cmd: Cmd) -> io::Result<()> {
    match cmd {
        Cmd::None => {}
        Cmd::Close => {
            let _ = tx.send(Cmd::Close);
        }
        Cmd::Send(msg) => {
            let _ = tx.send(Cmd::Send(msg));
        }
        Cmd::Connect { .. } => {} // WsClient owns the connection loop
        Cmd::PersistToken { token } => {
            persist_token(&token)?;
        }
        Cmd::LoadToken => {}
        Cmd::SetMatchId(_) => {} // stored in WsClient for resume-on-reconnect
        Cmd::ShowConfig => {}
    }
    Ok(())
}

fn persist_token(token: &str) -> io::Result<()> {
    let path = session_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    let json = serde_json::to_string(token).unwrap();
    std::fs::write(&path, json)
}

fn session_path() -> PathBuf {
    if let Ok(p) = std::env::var("TERMCHESS_SESSION_PATH") {
        return PathBuf::from(p);
    }
    #[allow(deprecated)]
    std::env::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".config/termchess/session.json")
}

/// Panic-safe terminal guard: restores raw mode / alternate screen on Drop.
pub struct TerminalGuard {
    terminal: Option<Terminal<CrosstermBackend<io::Stdout>>>,
    running: Arc<AtomicBool>,
}

impl TerminalGuard {
    pub fn new() -> io::Result<Self> {
        let running = Arc::new(AtomicBool::new(true));
        let r = running.clone();
        std::panic::set_hook(Box::new(move |info| {
            let _ = disable_raw_mode();
            let _ = execute!(io::stdout(), LeaveAlternateScreen);
            eprintln!("panic: {info}");
        }));
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen)?;
        // Enable mouse capture for click controls.
        execute!(stdout, crossterm::event::EnableMouseCapture)?;
        let backend = CrosstermBackend::new(stdout);
        let terminal = Terminal::new(backend)?;
        Ok(Self {
            terminal: Some(terminal),
            running: r,
        })
    }

    pub fn terminal_mut(&mut self) -> &mut Terminal<CrosstermBackend<io::Stdout>> {
        self.terminal.as_mut().unwrap()
    }

    pub fn running(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.running)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
        let _ = execute!(io::stdout(), crossterm::event::DisableMouseCapture);
        self.running.store(false, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ColorChoice, Config, PieceStyle, UrlSource};
    use crate::model::{Model, Screen};

    fn idle_match_model() -> Model {
        let config = Config {
            server_url: "ws://127.0.0.1:8080/ws".into(),
            username: "t".into(),
            url_source: UrlSource::Default,
            ascii: false,
            color: ColorChoice::Always,
            piece_style: PieceStyle::Pixel,
            version: "t".into(),
            manual_connect: false,
            offline: true,
            reduced_motion: false,
            engine: None,
        };
        let mut model = Model::new(config);
        model.screen = Screen::Match;
        model.board.clocks_white_ms = 180_000;
        model.board.clocks_black_ms = 180_000;
        model
    }

    #[test]
    fn idle_tick_does_not_trigger_redraw() {
        let mut model = idle_match_model();
        let seconds = (
            model.board.clocks_white_ms / 1000,
            model.board.clocks_black_ms / 1000,
        );
        // Establish the baseline so the first tick is not treated as a new
        // second boundary (mirrors the initial draw in `run`).
        let mut last = Some(seconds);
        for _ in 0..50 {
            assert!(
                !tick_should_redraw(&model, &mut last),
                "idle tick must not require a redraw when no clock second boundary is crossed"
            );
        }
        // Crossing a clock second boundary must trigger a redraw.
        model.board.clocks_white_ms = 179_000;
        let mut last = Some(seconds);
        assert!(
            tick_should_redraw(&model, &mut last),
            "crossing a clock second boundary requires a redraw"
        );
    }
}
