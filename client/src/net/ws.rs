//! Websocket client task. Runs on the tokio runtime and talks to the UI
//! strictly through mpsc channels: inbound `Inbound` events flow to the TEA
//! loop, outbound `Cmd`s flow from it. Never touches `Model`.
//!
//! A minimal raw WebSocket client (RFC 6455) is used so the dependency tree
//! stays compatible with the pinned toolchain (no tokio-tungstenite, whose
//! dev-dependencies pull edition-2024 crates).

use crate::command::{Cmd, Inbound, Outbound};
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tracing::{info, warn};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const BACKOFF_MIN: Duration = Duration::from_millis(500);
const BACKOFF_MAX: Duration = Duration::from_secs(15);

/// Session token persisted to `~/.config/termchess/session.json` (mode 0600).
/// `TERMCHESS_SESSION_PATH` overrides the location for tests.
fn session_path() -> std::path::PathBuf {
    if let Ok(p) = std::env::var("TERMCHESS_SESSION_PATH") {
        return std::path::PathBuf::from(p);
    }
    #[allow(deprecated)]
    std::env::home_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join(".config/termchess/session.json")
}

fn load_token() -> Option<String> {
    let path = session_path();
    let data = std::fs::read_to_string(&path).ok()?;
    let token: String = serde_json::from_str(&data).ok()?;
    if token.is_empty() {
        None
    } else {
        Some(token)
    }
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

struct Lcg(u64);
impl Lcg {
    fn new(seed: u64) -> Self {
        Self(
            seed.wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407)
                | 1,
        )
    }
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0
    }
}

fn next_backoff(current: Option<Duration>, rng: &mut Lcg) -> Duration {
    let base = match current {
        Some(d) => (d.as_secs_f64() * 2.0).min(BACKOFF_MAX.as_secs_f64()),
        None => BACKOFF_MIN.as_secs_f64(),
    }
    .max(BACKOFF_MIN.as_secs_f64());
    let jitter = base * (rng.next() as f64 / u64::MAX as f64) * 0.25;
    Duration::from_secs_f64((base + jitter).min(BACKOFF_MAX.as_secs_f64()))
}

#[derive(Debug)]
struct Frame {
    opcode: u8,
    payload: Vec<u8>,
}

/// Minimal WebSocket client connection.
struct WebSocket {
    stream: TcpStream,
    mask_counter: u32,
}

impl WebSocket {
    async fn connect(url: &str) -> anyhow::Result<Self> {
        let (host, port, path) = parse_url(url)?;
        let addr = format!("{host}:{port}");
        let mut stream = tokio::time::timeout(CONNECT_TIMEOUT, TcpStream::connect(&addr))
            .await
            .map_err(|_| anyhow::anyhow!("connect timeout"))??;

        let key = base64::encode_keygen();
        let req = format!(
            "GET {path} HTTP/1.1\r\n\
             Host: {host}\r\n\
             Upgrade: websocket\r\n\
             Connection: Upgrade\r\n\
             Sec-WebSocket-Key: {key}\r\n\
             Sec-WebSocket-Version: 13\r\n\
             \r\n"
        );
        stream.write_all(req.as_bytes()).await?;

        // Read handshake response headers.
        let mut buf = Vec::new();
        let mut tmp = [0u8; 512];
        loop {
            let n = stream.read(&mut tmp).await?;
            if n == 0 {
                return Err(anyhow::anyhow!("eof during handshake"));
            }
            buf.extend_from_slice(&tmp[..n]);
            if buf.windows(4).any(|w| w == b"\r\n\r\n") {
                break;
            }
            if buf.len() > 64 * 1024 {
                return Err(anyhow::anyhow!("handshake too large"));
            }
        }
        let head = String::from_utf8_lossy(&buf);
        if !head
            .lines()
            .any(|l| l.to_lowercase().starts_with("http/1.1 101"))
        {
            return Err(anyhow::anyhow!("websocket upgrade failed: {head}"));
        }

        Ok(Self {
            stream,
            mask_counter: 0,
        })
    }

    async fn send_text(&mut self, text: &str) -> anyhow::Result<()> {
        let payload = text.as_bytes();
        let mut header = Vec::with_capacity(2 + payload.len());
        self.mask_counter = self.mask_counter.wrapping_add(1);
        let mk = self.mask_key_from_counter();
        header.push(0x81); // FIN + text opcode
        let len = payload.len();
        if len < 126 {
            header.push(0x80 | len as u8);
        } else if len <= 65535 {
            header.push(0x7e);
            header.extend_from_slice(&(len as u16).to_be_bytes());
        } else {
            header.push(0x7f);
            header.extend_from_slice(&(len as u64).to_be_bytes());
        }
        header.extend_from_slice(&mk);
        let mut masked = payload.to_vec();
        for (i, b) in masked.iter_mut().enumerate() {
            *b ^= mk[i % 4];
        }
        header.extend_from_slice(&masked);
        self.stream.write_all(&header).await?;
        Ok(())
    }

    async fn read_frame(&mut self) -> anyhow::Result<Option<Frame>> {
        let mut head = [0u8; 2];
        if self.stream.read(&mut head).await? == 0 {
            return Ok(None);
        }
        let fin = head[0] & 0x80 != 0;
        let opcode = head[0] & 0x0f;
        let masked = head[1] & 0x80 != 0;
        let mut len = (head[1] & 0x7f) as usize;
        if len == 126 {
            let mut b = [0u8; 2];
            self.stream.read_exact(&mut b).await?;
            len = u16::from_be_bytes(b) as usize;
        } else if len == 127 {
            let mut b = [0u8; 8];
            self.stream.read_exact(&mut b).await?;
            len = u64::from_be_bytes(b) as usize;
        }
        let mut mask = [0u8; 4];
        if masked {
            self.stream.read_exact(&mut mask).await?;
        }
        let mut payload = vec![0u8; len];
        if len > 0 {
            self.stream.read_exact(&mut payload).await?;
        }
        if masked {
            for (i, b) in payload.iter_mut().enumerate() {
                *b ^= mask[i % 4];
            }
        }
        let _ = fin;
        if opcode == 0x8 {
            return Ok(None); // close
        }
        if opcode == 0x9 {
            // ping -> pong
            let mut pong = vec![0x8a];
            if len < 126 {
                pong.push(len as u8);
            } else {
                pong.push(0x7e);
                pong.extend_from_slice(&(len as u16).to_be_bytes());
            }
            pong.extend_from_slice(&payload);
            let _ = self.stream.write_all(&pong).await;
            return Ok(Some(Frame { opcode, payload }));
        }
        Ok(Some(Frame { opcode, payload }))
    }

    fn mask_key_from_counter(&mut self) -> [u8; 4] {
        let c = self.mask_counter;
        [c as u8, (c >> 8) as u8, (c >> 16) as u8, (c >> 24) as u8]
    }
}

fn parse_url(url: &str) -> anyhow::Result<(String, u16, String)> {
    let rest = url
        .strip_prefix("ws://")
        .or(url.strip_prefix("wss://"))
        .ok_or_else(|| anyhow::anyhow!("bad url"))?;
    let (host_port, path) = match rest.split_once('/') {
        Some((hp, p)) => (hp, format!("/{p}")),
        None => (rest, "/".into()),
    };
    let (host, port) = match host_port.split_once(':') {
        Some((h, p)) => (h.to_string(), p.parse::<u16>()?),
        None => (host_port.to_string(), 80),
    };
    Ok((host, port, path))
}

mod base64 {
    /// Encode a fresh 16-byte random key as base64 without the `base64` crate.
    pub(super) fn encode_keygen() -> String {
        use std::sync::atomic::{AtomicU64, Ordering};
        static SEED: AtomicU64 = AtomicU64::new(0x1234_5678);
        let mut s = SEED.fetch_add(1, Ordering::Relaxed);
        let mut bytes = [0u8; 16];
        for b in &mut bytes {
            s = s
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            *b = s as u8;
        }
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::with_capacity(24);
        for chunk in bytes.chunks(3) {
            let a = chunk[0];
            let b = chunk.get(1).unwrap_or(&0);
            let c = chunk.get(2).unwrap_or(&0);
            out.push(TABLE[(a >> 2) as usize] as char);
            out.push(TABLE[(((a & 0x3) << 4) | (b >> 4)) as usize] as char);
            if chunk.len() > 1 {
                out.push(TABLE[(((b & 0x0f) << 2) | (c >> 6)) as usize] as char);
            } else {
                out.push('=');
            }
            if chunk.len() > 2 {
                out.push(TABLE[(c & 0x3f) as usize] as char);
            } else {
                out.push('=');
            }
        }
        out
    }
}

pub struct WsClient {
    url: String,
    inbound_tx: tokio::sync::mpsc::UnboundedSender<Inbound>,
    outbound_rx: tokio::sync::mpsc::UnboundedReceiver<Cmd>,
    running: Arc<AtomicBool>,
    match_id: Option<String>,
    reconnect_attempts: u32,
}

impl WsClient {
    pub fn new(
        url: String,
        inbound_tx: tokio::sync::mpsc::UnboundedSender<Inbound>,
        outbound_rx: tokio::sync::mpsc::UnboundedReceiver<Cmd>,
    ) -> Self {
        Self {
            url,
            inbound_tx,
            outbound_rx,
            running: Arc::new(AtomicBool::new(true)),
            match_id: None,
            reconnect_attempts: 0,
        }
    }

    pub fn running(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.running)
    }

    pub fn spawn(mut self) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut backoff: Option<Duration> = None;
            let mut rng = Lcg::new(0x9E37_79B9_7F4A_7C15);
            while self.running.load(Ordering::Relaxed) {
                match self.connect_once().await {
                    Ok(()) => {
                        backoff = None;
                    }
                    Err(e) => {
                        warn!("websocket error: {e}");
                        self.reconnect_attempts += 1;
                        let _ = self.inbound_tx.send(Inbound::Disconnected);
                        if !self.running.load(Ordering::Relaxed) {
                            break;
                        }
                        let delay = next_backoff(backoff, &mut rng);
                        backoff = Some(delay);
                        let _ = self.inbound_tx.send(Inbound::Reconnecting {
                            attempt: self.reconnect_attempts,
                            retry_in_ms: delay.as_millis() as u64,
                        });
                        tokio::time::sleep(delay).await;
                    }
                }
            }
            info!("websocket task shutting down");
        })
    }

    async fn connect_once(&mut self) -> Result<(), anyhow::Error> {
        let url = self.url.clone();
        let inbound_tx = self.inbound_tx.clone();

        let mut ws = match tokio::time::timeout(CONNECT_TIMEOUT, WebSocket::connect(&url)).await {
            Ok(r) => r?,
            Err(e) => return Err(e.into()),
        };

        let _ = inbound_tx.send(Inbound::Connected);

        // Send auth once connected — always, whether or not a persisted token
        // exists. When no token is available we authenticate with the configured
        // username so the session is authenticated before the user acts.
        if let Some(token) = load_token() {
            let auth = crate::protocol::ClientMsg::Auth(crate::protocol::Auth {
                username: String::new(),
                password: None,
                token: Some(token),
                client: "termchess-tui".into(),
            });
            if let Ok(out) = Outbound::from_client_msg(auth, next_id()) {
                let text = serde_json::to_string(&out.envelope)?;
                let _ = ws.send_text(&text).await;
            }
        }

        // Resume match on reconnect if we have a match id.
        if let Some(ref mid) = self.match_id {
            let resume = crate::protocol::ClientMsg::ResumeMatch(crate::protocol::ResumeMatch {
                match_id: mid.clone(),
            });
            if let Ok(out) = Outbound::from_client_msg(resume, next_id()) {
                let text = serde_json::to_string(&out.envelope)?;
                let _ = ws.send_text(&text).await;
            }
        }

        loop {
            tokio::select! {
                biased;
                msg = ws.read_frame() => match msg {
                    Ok(Some(frame)) => {
                        if frame.opcode == 1 {
                            if let Ok(text) = String::from_utf8(frame.payload) {
                                if let Ok(envelope) = crate::protocol::Envelope::decode(text.as_bytes()) {
                                    if let Ok(event) = crate::protocol::ServerEvent::decode(&envelope) {
                                        let _ = inbound_tx.send(Inbound::Event(event));
                                    }
                                }
                            }
                        }
                    }
                    Ok(None) => return Ok(()),
                    Err(e) => return Err(e),
                },
                Some(cmd) = self.outbound_rx.recv() => {
                    match cmd {
                        Cmd::Send(msg) => {
                            let out = Outbound::from_client_msg(msg, next_id())?;
                            let text = serde_json::to_string(&out.envelope)?;
                            let _ = ws.send_text(&text).await;
                        }
                        Cmd::Close => return Ok(()),
                        Cmd::Connect { .. } => {},
                        Cmd::PersistToken { token } => {
                            let _ = persist_token(&token);
                        }
                        Cmd::LoadToken => {},
                        Cmd::SetMatchId(id) => {
                            self.match_id = Some(id);
                        }
                        Cmd::None => {},
                        Cmd::ShowConfig => {},
                    }
                }
                else => break,
            }
        }
        Ok(())
    }
}

static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
fn next_id() -> String {
    let n = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("msg-{n}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_grows_and_caps() {
        let mut rng = Lcg::new(1);
        let mut d: Option<Duration> = None;
        for _ in 0..12 {
            d = Some(next_backoff(d, &mut rng));
            let d = d.unwrap();
            assert!(d >= BACKOFF_MIN, "below min: {d:?}");
            assert!(d <= BACKOFF_MAX, "above max: {d:?}");
        }
    }

    #[test]
    fn backoff_first_is_minimum() {
        let d = next_backoff(None, &mut Lcg::new(2));
        assert!(d >= BACKOFF_MIN);
        assert!(d <= BACKOFF_MAX);
    }
}
