//! TEA runtime: wires crossterm, tokio, the websocket task and the pure
//! `update`/`view` into a 60 FPS render loop with a 250 ms tick.

use crate::command::{Cmd, Inbound};
use crate::config::Config;
use crate::message::Msg;
use crate::model::{ConnStatus, Model, Screen};
use crate::net::ws::WsClient;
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

/// Target render interval (60 FPS ≈ 16 ms) — always responsive, even when idle.
const IDLE_RENDER_MS: u64 = 16;
/// Game tick interval (250 ms).
const TICK_MS: u64 = 250;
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

        // Offline mode: no websocket needed. Skip spawning the WsClient task
        // and go straight to the lobby with a connected state.
        let ws_running = if self.config.offline {
            let _ = inbound_tx.send(Inbound::Connected);
            Arc::new(AtomicBool::new(true))
        } else {
            let ws = WsClient::new(self.config.server_url.clone(), inbound_tx, outbound_rx);
            let ws_running = ws.running();
            let _ws_handle = ws.spawn();
            ws_running
        };

        // Input thread: blocking crossterm reads -> Msg::Input/Msg::Mouse.
        let input_tx = msg_tx.clone();
        let input_running = Arc::new(AtomicBool::new(true));
        let ir = input_running.clone();
        thread::spawn(move || {
            while ir.load(Ordering::Relaxed) {
                if let Ok(event) = crossterm::event::read() {
                    match event {
                        crossterm::event::Event::Key(_) => {
                            let _ = input_tx.send(Msg::Input(event));
                        }
                        crossterm::event::Event::Mouse(m) => {
                            let _ = input_tx.send(Msg::Mouse(m));
                        }
                        _ => {}
                    }
                }
            }
        });

        let mut tick_interval = tokio::time::interval(Duration::from_millis(TICK_MS));
        tick_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        tokio::pin!(tick_interval);

        let mut model = Model::new(self.config.clone());
        // Auto-connect on startup unless `--manual-connect` was passed.
        // Offline mode skips the connect screen entirely.
        if !self.config.manual_connect && !self.config.offline {
            model.screen = Screen::Lobby;
            model.conn = ConnStatus::Connecting;
        }
        let mut tick_count: u64 = 0;
        let mut quit = false;
        let mut last_frame = Instant::now();

        let _ = terminal.draw(|frame| {
            let size = frame.area();
            let buf = frame.buffer_mut();
            view::render(buf, size, &model, tick_count);
        });

        while !quit
            && !model.should_quit
            && running.load(Ordering::Relaxed)
            && ws_running.load(Ordering::Relaxed)
        {
            let mut needs_render = false;
            let mut processed = 0usize;

            // Adaptive pacing: 60 FPS (~16 ms) while an animation is running,
            // ~100 ms when idle so CPU stays near 0%.
            let render_sleep = tokio::time::sleep(Duration::from_millis(IDLE_RENDER_MS));
            tokio::pin!(render_sleep);

            tokio::select! {
                biased;
                _ = &mut render_sleep => needs_render = true,
                _ = tick_interval.tick() => {
                    if let Some(cmd) = crate::update::update(&mut model, Msg::Tick) {
                        exec(&outbound_tx, &mut model, cmd)?;
                    }
                    needs_render = true;
                }
                Some(msg) = msg_rx.recv() => {
                    processed += 1;
                    if matches!(msg, Msg::Quit) { quit = true; }
                    if let Some(cmd) = crate::update::update(&mut model, msg) {
                        exec(&outbound_tx, &mut model, cmd)?;
                    }
                }
                Some(inb) = inbound_rx.recv() => {
                    processed += 1;
                    let msg = match inb {
                        Inbound::Connected => Msg::Connected { user: None },
                        Inbound::Disconnected => Msg::Disconnected,
                        Inbound::Reconnecting { attempt, retry_in_ms } => {
                            Msg::Reconnecting { attempt, retry_in_ms }
                        }
                        Inbound::Event(ev) => Msg::ServerEvent(ev),
                    };
                    if let Some(cmd) = crate::update::update(&mut model, msg) {
                        exec(&outbound_tx, &mut model, cmd)?;
                    }
                }
                else => break,
            }

            // Drain remaining input/inbound messages, bounded per frame.
            while processed < MAX_INBOUND_PER_FRAME {
                let mut progressed = false;
                if let Ok(msg) = msg_rx.try_recv() {
                    progressed = true;
                    processed += 1;
                    if matches!(msg, Msg::Quit) {
                        quit = true;
                        break;
                    }
                    if let Some(cmd) = crate::update::update(&mut model, msg) {
                        exec(&outbound_tx, &mut model, cmd)?;
                    }
                }
                if quit {
                    break;
                }
                if let Ok(inb) = inbound_rx.try_recv() {
                    progressed = true;
                    processed += 1;
                    let msg = match inb {
                        Inbound::Connected => Msg::Connected { user: None },
                        Inbound::Disconnected => Msg::Disconnected,
                        Inbound::Reconnecting {
                            attempt,
                            retry_in_ms,
                        } => Msg::Reconnecting {
                            attempt,
                            retry_in_ms,
                        },
                        Inbound::Event(ev) => Msg::ServerEvent(ev),
                    };
                    if let Some(cmd) = crate::update::update(&mut model, msg) {
                        exec(&outbound_tx, &mut model, cmd)?;
                    }
                }
                if !progressed {
                    break;
                }
            }

            if quit {
                break;
            }
            if model.should_quit {
                break;
            }

            tick_count += 1;
            let now = Instant::now();
            let dt_ms = now.duration_since(last_frame).as_millis() as u64;
            last_frame = now;

            let needs_render = needs_render || processed > 0 || !model.board.anim_events.is_empty();
            if needs_render {
                let dt = Duration::from_millis(dt_ms);

                // Begin/End synchronized update keeps Kitty, Ghostty, WezTerm
                // and Windows Terminal tear-free during fast particle motion.
                {
                    let backend = terminal.backend_mut();
                    let _ =
                        crossterm::execute!(backend, crossterm::terminal::BeginSynchronizedUpdate);
                }
                let _ = terminal.draw(|frame| {
                    let size = frame.area();
                    let buf = frame.buffer_mut();
                    view::render(buf, size, &model, tick_count);
                    let events: Vec<crate::model::AnimEvent> =
                        std::mem::take(&mut model.board.anim_events);
                    // VFX (tachyonfx / AnimManager) disabled while the parallel
                    // `anim` tab finishes; anim events are drained here.
                    let _ = (events, dt);
                });
                {
                    let backend = terminal.backend_mut();
                    let _ =
                        crossterm::execute!(backend, crossterm::terminal::EndSynchronizedUpdate);
                }
            }
        }

        input_running.store(false, Ordering::Relaxed);
        Ok(())
    }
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
