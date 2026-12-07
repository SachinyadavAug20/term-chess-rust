//! Integration tests for the websocket client (public API only).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use termchess::command::{Cmd, Inbound};
use termchess::net::ws::WsClient;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const WS_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

#[allow(clippy::needless_range_loop)]
fn sha1_digest(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let mut msg = data.to_vec();
    let bit_len = (msg.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = if i < 20 {
                ((b & c) | ((!b) & d), 0x5A827999)
            } else if i < 40 {
                (b ^ c ^ d, 0x6ED9EBA1)
            } else if i < 60 {
                ((b & c) | (b & d) | (c & d), 0x8F1BBCDC)
            } else {
                (b ^ c ^ d, 0xCA62C1D6)
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    let mut out = [0u8; 20];
    for i in 0..5 {
        out[i * 4..(i + 1) * 4].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}

const B64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let a = chunk[0];
        let b = chunk.get(1).copied().unwrap_or(0);
        let c = chunk.get(2).copied().unwrap_or(0);
        out.push(B64_TABLE[(a >> 2) as usize] as char);
        out.push(B64_TABLE[(((a & 0x3) << 4) | (b >> 4)) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64_TABLE[(((b & 0x0f) << 2) | (c >> 6)) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(B64_TABLE[(c & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

async fn ws_server(listener: TcpListener, shutdown: Arc<AtomicBool>) {
    let (mut stream, _) = listener.accept().await.unwrap();
    let mut buf = Vec::new();
    let mut tmp = [0u8; 512];
    loop {
        match stream.read(&mut tmp).await {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                if buf.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let lossy = String::from_utf8_lossy(&buf);
    let key = lossy
        .lines()
        .find(|l| l.to_lowercase().starts_with("sec-websocket-key:"))
        .and_then(|l| l.split_once(':').map(|(_, v)| v.trim()))
        .unwrap_or("");
    let key_owned = key.to_string();
    let accept = base64_encode(&sha1_digest(format!("{key_owned}{WS_GUID}").as_bytes()));
    let response = format!(
        "HTTP/1.1 101 Switching Protocols\r\n\
         Upgrade: websocket\r\n\
         Connection: Upgrade\r\n\
         Sec-WebSocket-Accept: {accept}\r\n\
         \r\n"
    );
    let _ = stream.write_all(response.as_bytes()).await;

    while shutdown.load(Ordering::Relaxed) {
        let mut head = [0u8; 2];
        if stream.read(&mut head).await.is_err() || head[0] == 0 {
            break;
        }
        let opcode = head[0] & 0x0f;
        let masked = head[1] & 0x80 != 0;
        let mut len = (head[1] & 0x7f) as usize;
        if len == 126 {
            let mut b = [0u8; 2];
            if stream.read_exact(&mut b).await.is_err() {
                break;
            }
            len = u16::from_be_bytes(b) as usize;
        } else if len == 127 {
            break;
        }
        if masked {
            let mut mask = [0u8; 4];
            if stream.read_exact(&mut mask).await.is_err() {
                break;
            }
            let _ = mask;
        }
        if len > 0 {
            let mut payload = vec![0u8; len];
            if stream.read_exact(&mut payload).await.is_err() {
                break;
            }
            let _ = payload;
        }
        if opcode == 0x8 {
            let _ = stream.write_all(&[0x88, 0]).await;
            break;
        }
    }
}

#[tokio::test]
async fn connect_and_close() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let shutdown = Arc::new(AtomicBool::new(true));
    let srv_shutdown = shutdown.clone();
    let server = tokio::spawn(async move { ws_server(listener, srv_shutdown).await });

    let url = format!("ws://{addr}");
    let (inbound_tx, mut inbound_rx) = tokio::sync::mpsc::unbounded_channel();
    let (outbound_tx, outbound_rx) = tokio::sync::mpsc::unbounded_channel();

    let client = WsClient::new(url, inbound_tx, outbound_rx);
    let _running = client.running();
    client.spawn();

    let mut connected = false;
    for _ in 0..200 {
        if let Ok(Some(Inbound::Connected)) =
            tokio::time::timeout(Duration::from_millis(50), inbound_rx.recv()).await
        {
            connected = true;
            break;
        }
    }
    assert!(connected);

    let _ = outbound_tx.send(Cmd::Close);
    shutdown.store(false, Ordering::Relaxed);
    let _ = server.await;
}
