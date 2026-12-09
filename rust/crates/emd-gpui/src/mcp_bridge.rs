use std::io::{ErrorKind, Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const WS_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
const DEFAULT_WS_URL: &str = "ws://127.0.0.1:4789/ws";

pub struct PendingMcpCall {
    pub id: serde_json::Value,
    pub method: String,
    pub params: serde_json::Value,
    reply_tx: SyncSender<Result<serde_json::Value, String>>,
}

impl PendingMcpCall {
    pub fn reply(self, res: Result<serde_json::Value, String>) {
        let _ = self.reply_tx.send(res);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct McpCapabilities {
    pub edit: bool,
    pub analyzer: bool,
    pub export: bool,
    pub ai: bool,
}

impl Default for McpCapabilities {
    fn default() -> Self {
        Self {
            edit: true,
            analyzer: true,
            export: true,
            ai: true,
        }
    }
}

pub struct McpBridgeHandle {
    stop: Arc<AtomicBool>,
    connected: Arc<AtomicBool>,
    title: Arc<Mutex<String>>,
    capabilities: Arc<Mutex<McpCapabilities>>,
    caps_dirty: Arc<AtomicBool>,
    rx: Mutex<Receiver<PendingMcpCall>>,
    thread: Option<JoinHandle<()>>,
}

impl McpBridgeHandle {
    pub fn configured_url() -> String {
        std::env::var("EMD_MCP_URL")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_WS_URL.to_string())
    }

    pub fn start(title: String) -> Self {
        Self::start_with_caps(title, McpCapabilities::default())
    }

    pub fn start_with_caps(title: String, caps: McpCapabilities) -> Self {
        Self::start_with_url_and_caps(Self::configured_url(), title, caps)
    }

    pub fn start_with_url(url: String, initial_title: String) -> Self {
        Self::start_with_url_and_caps(url, initial_title, McpCapabilities::default())
    }

    pub fn start_with_url_and_caps(
        url: String,
        initial_title: String,
        initial_caps: McpCapabilities,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let connected = Arc::new(AtomicBool::new(false));
        let title = Arc::new(Mutex::new(initial_title));
        let capabilities = Arc::new(Mutex::new(initial_caps));
        let caps_dirty = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel::<PendingMcpCall>();

        let stop_bg = Arc::clone(&stop);
        let conn_bg = Arc::clone(&connected);
        let title_bg = Arc::clone(&title);
        let caps_bg = Arc::clone(&capabilities);
        let dirty_bg = Arc::clone(&caps_dirty);

        let handle = thread::Builder::new()
            .name("emd-mcp-ws".to_string())
            .spawn(move || {
                run_loop(&url, stop_bg, conn_bg, title_bg, caps_bg, dirty_bg, tx);
            })
            .ok();

        Self {
            stop,
            connected,
            title,
            capabilities,
            caps_dirty,
            rx: Mutex::new(rx),
            thread: handle,
        }
    }

    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::Relaxed)
    }

    pub fn update_title(&self, next: String) {
        if let Ok(mut guard) = self.title.lock() {
            *guard = next;
        }
    }

    pub fn update_capabilities(&self, caps: McpCapabilities) {
        if let Ok(mut guard) = self.capabilities.lock()
            && *guard != caps
        {
            *guard = caps;
            self.caps_dirty.store(true, Ordering::Relaxed);
        }
    }

    pub fn try_recv(&self) -> Option<PendingMcpCall> {
        self.rx.lock().ok()?.try_recv().ok()
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.connected.store(false, Ordering::Relaxed);
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
    }
}

impl Drop for McpBridgeHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct WsEndpoint {
    host: String,
    port: u16,
    path: String,
}

fn parse_ws_url(url: &str) -> Option<WsEndpoint> {
    let rest = url.strip_prefix("ws://")?;
    let (host_port, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let (host, port) = match host_port.rsplit_once(':') {
        Some((h, p)) => (h.to_string(), p.parse::<u16>().ok()?),
        None => (host_port.to_string(), 80),
    };
    Some(WsEndpoint {
        host,
        port,
        path: if path.is_empty() { "/".to_string() } else { path.to_string() },
    })
}

fn sha1_digest(input: &[u8]) -> [u8; 20] {
    let mut msg = input.to_vec();
    let bit_len = (input.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    for chunk in msg.chunks_exact(64) {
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
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDCu32),
                _ => (b ^ c ^ d, 0xCA62C1D6u32),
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
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn ws_accept_for_key(key: &str) -> String {
    let mut buf = Vec::with_capacity(key.len() + WS_GUID.len());
    buf.extend_from_slice(key.as_bytes());
    buf.extend_from_slice(WS_GUID.as_bytes());
    base64_encode(&sha1_digest(&buf))
}

fn encode_client_frame(opcode: u8, payload: &[u8], mask: [u8; 4]) -> Vec<u8> {
    let len = payload.len();
    let mut out = Vec::with_capacity(len + 14);
    out.push(0x80 | (opcode & 0x0f));
    if len < 126 {
        out.push(0x80 | (len as u8));
    } else if len <= 65535 {
        out.push(0x80 | 126);
        out.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        out.push(0x80 | 127);
        out.extend_from_slice(&(len as u64).to_be_bytes());
    }
    out.extend_from_slice(&mask);
    for (i, &b) in payload.iter().enumerate() {
        out.push(b ^ mask[i & 3]);
    }
    out
}

#[derive(Debug)]
struct WsFrame {
    fin: bool,
    opcode: u8,
    payload: Vec<u8>,
}

fn decode_next_frame(buf: &mut Vec<u8>) -> Option<WsFrame> {
    if buf.len() < 2 {
        return None;
    }
    let b0 = buf[0];
    let b1 = buf[1];
    let fin = (b0 & 0x80) != 0;
    let opcode = b0 & 0x0f;
    let masked = (b1 & 0x80) != 0;
    let mut pos = 2usize;
    let mut payload_len = (b1 & 0x7f) as usize;
    if payload_len == 126 {
        if buf.len() < pos + 2 {
            return None;
        }
        payload_len = u16::from_be_bytes([buf[pos], buf[pos + 1]]) as usize;
        pos += 2;
    } else if payload_len == 127 {
        if buf.len() < pos + 8 {
            return None;
        }
        let mut raw = [0u8; 8];
        raw.copy_from_slice(&buf[pos..pos + 8]);
        payload_len = u64::from_be_bytes(raw) as usize;
        pos += 8;
    }
    let mask_len = if masked { 4 } else { 0 };
    if buf.len() < pos + mask_len + payload_len {
        return None;
    }
    let mut payload = buf[pos + mask_len..pos + mask_len + payload_len].to_vec();
    if masked {
        let mask = [buf[pos], buf[pos + 1], buf[pos + 2], buf[pos + 3]];
        for (i, byte) in payload.iter_mut().enumerate() {
            *byte ^= mask[i & 3];
        }
    }
    buf.drain(..pos + mask_len + payload_len);
    Some(WsFrame {
        fin,
        opcode,
        payload,
    })
}

fn next_mask(seq: &mut u64) -> [u8; 4] {
    *seq = seq.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    ((*seq >> 32) as u32).to_be_bytes()
}

fn handshake(stream: &mut TcpStream, ep: &WsEndpoint, seq: &mut u64) -> Result<Vec<u8>, String> {
    let mut key_bytes = [0u8; 16];
    for chunk in key_bytes.chunks_exact_mut(4) {
        chunk.copy_from_slice(&next_mask(seq));
    }
    let ws_key = base64_encode(&key_bytes);
    let expected_accept = ws_accept_for_key(&ws_key);

    let req = format!(
        "GET {} HTTP/1.1\r\nHost: {}:{}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {}\r\nSec-WebSocket-Version: 13\r\n\r\n",
        ep.path, ep.host, ep.port, ws_key
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("ws handshake write failed: {e}"))?;

    let mut hdr_buf = Vec::new();
    let mut chunk = [0u8; 1024];
    let header_end = loop {
        let n = stream
            .read(&mut chunk)
            .map_err(|e| format!("ws handshake read failed: {e}"))?;
        if n == 0 {
            return Err("ws handshake closed by peer".to_string());
        }
        hdr_buf.extend_from_slice(&chunk[..n]);
        if let Some(pos) = hdr_buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos + 4;
        }
        if hdr_buf.len() > 16 * 1024 {
            return Err("ws handshake header too large".to_string());
        }
    };

    let hdr_str = String::from_utf8_lossy(&hdr_buf[..header_end]);
    let mut lines = hdr_str.split("\r\n");
    let status = lines.next().unwrap_or("");
    if !status.contains(" 101 ") {
        return Err(format!("unexpected ws status: {status}"));
    }
    let mut got_accept = false;
    for line in lines {
        if let Some((name, val)) = line.split_once(':')
            && name.trim().eq_ignore_ascii_case("sec-websocket-accept")
            && val.trim() == expected_accept
        {
            got_accept = true;
        }
    }
    if !got_accept {
        return Err("missing or mismatched Sec-WebSocket-Accept".to_string());
    }

    Ok(hdr_buf[header_end..].to_vec())
}

fn run_loop(
    url: &str,
    stop: Arc<AtomicBool>,
    connected: Arc<AtomicBool>,
    title: Arc<Mutex<String>>,
    capabilities: Arc<Mutex<McpCapabilities>>,
    caps_dirty: Arc<AtomicBool>,
    tx: mpsc::Sender<PendingMcpCall>,
) {
    let Some(ep) = parse_ws_url(url) else {
        return;
    };
    let mut rng_seq: u64 = 0x517c_c1b7_2722_0a95;
    let addr = format!("{}:{}", ep.host, ep.port);

    while !stop.load(Ordering::Relaxed) {
        let Ok(sock_addr) = addr.parse() else {
            thread::sleep(Duration::from_millis(500));
            continue;
        };
        match TcpStream::connect_timeout(&sock_addr, Duration::from_millis(500)) {
            Ok(mut stream) => {
                let _ = stream.set_read_timeout(Some(Duration::from_millis(120)));
                let _ = stream.set_write_timeout(Some(Duration::from_millis(2000)));
                match handshake(&mut stream, &ep, &mut rng_seq) {
                    Ok(mut in_buf) => {
                        connected.store(true, Ordering::Relaxed);
                        let board_title = title
                            .lock()
                            .map(|g| g.clone())
                            .unwrap_or_else(|_| "EMD".to_string());
                        let cur_caps = capabilities.lock().map(|g| *g).unwrap_or_default();
                        caps_dirty.store(false, Ordering::Relaxed);
                        let hello = serde_json::json!({
                            "type": "hello",
                            "title": board_title,
                            "url": "emd-desktop://local",
                            "client": "emd-desktop",
                            "capabilities": {
                                "edit": cur_caps.edit,
                                "analyzer": cur_caps.analyzer,
                                "export": cur_caps.export,
                                "ai": cur_caps.ai,
                            },
                        })
                        .to_string();
                        let hello_frame =
                            encode_client_frame(0x01, hello.as_bytes(), next_mask(&mut rng_seq));
                        if stream.write_all(&hello_frame).is_err() {
                            connected.store(false, Ordering::Relaxed);
                            continue;
                        }

                        let mut frags: Vec<u8> = Vec::new();
                        let mut tmp = [0u8; 4096];
                        'conn: while !stop.load(Ordering::Relaxed) {
                            if caps_dirty.swap(false, Ordering::Relaxed) {
                                let c = capabilities.lock().map(|g| *g).unwrap_or_default();
                                let cap_msg = serde_json::json!({
                                    "type": "capabilities",
                                    "capabilities": {
                                        "edit": c.edit,
                                        "analyzer": c.analyzer,
                                        "export": c.export,
                                        "ai": c.ai,
                                    }
                                })
                                .to_string();
                                let frame = encode_client_frame(
                                    0x01,
                                    cap_msg.as_bytes(),
                                    next_mask(&mut rng_seq),
                                );
                                if stream.write_all(&frame).is_err() {
                                    break 'conn;
                                }
                            }
                            match stream.read(&mut tmp) {
                                Ok(0) => break 'conn,
                                Ok(n) => {
                                    in_buf.extend_from_slice(&tmp[..n]);
                                    while let Some(frame) = decode_next_frame(&mut in_buf) {
                                        match frame.opcode {
                                            0x08 => {
                                                let close_f = encode_client_frame(
                                                    0x08,
                                                    &[],
                                                    next_mask(&mut rng_seq),
                                                );
                                                let _ = stream.write_all(&close_f);
                                                break 'conn;
                                            }
                                            0x09 => {
                                                let pong = encode_client_frame(
                                                    0x0a,
                                                    &frame.payload,
                                                    next_mask(&mut rng_seq),
                                                );
                                                if stream.write_all(&pong).is_err() {
                                                    break 'conn;
                                                }
                                            }
                                            0x0a => {}
                                            0x01 | 0x02 | 0x00 => {
                                                if frame.opcode != 0x00 {
                                                    frags.clear();
                                                }
                                                frags.extend_from_slice(&frame.payload);
                                                if frame.fin {
                                                    let raw = String::from_utf8_lossy(&frags);
                                                    if let Some(reply_str) =
                                                        handle_raw_rpc(&raw, &tx)
                                                    {
                                                        let out_frame = encode_client_frame(
                                                            0x01,
                                                            reply_str.as_bytes(),
                                                            next_mask(&mut rng_seq),
                                                        );
                                                        if stream.write_all(&out_frame).is_err() {
                                                            break 'conn;
                                                        }
                                                    }
                                                    frags.clear();
                                                }
                                            }
                                            _ => {}
                                        }
                                    }
                                }
                                Err(e)
                                    if matches!(
                                        e.kind(),
                                        ErrorKind::WouldBlock | ErrorKind::TimedOut
                                    ) => {}
                                Err(_) => break 'conn,
                            }
                        }
                        connected.store(false, Ordering::Relaxed);
                    }
                    Err(_) => {
                        connected.store(false, Ordering::Relaxed);
                    }
                }
            }
            Err(_) => {
                connected.store(false, Ordering::Relaxed);
            }
        }

        let wait_until = Instant::now() + Duration::from_millis(1200);
        while !stop.load(Ordering::Relaxed) && Instant::now() < wait_until {
            thread::sleep(Duration::from_millis(100));
        }
    }
}

fn handle_raw_rpc(raw: &str, tx: &mpsc::Sender<PendingMcpCall>) -> Option<String> {
    let val: serde_json::Value = serde_json::from_str(raw).ok()?;
    let id = val.get("id")?.clone();
    if id.is_null() {
        return None;
    }
    let method = val.get("method")?.as_str()?.to_string();
    let params = val
        .get("params")
        .cloned()
        .unwrap_or_else(|| serde_json::json!({}));

    let (reply_tx, reply_rx) = mpsc::sync_channel::<Result<serde_json::Value, String>>(1);
    let call = PendingMcpCall {
        id: id.clone(),
        method,
        params,
        reply_tx,
    };
    if tx.send(call).is_err() {
        return Some(
            serde_json::json!({
                "id": id,
                "error": { "message": "Desktop board closed" }
            })
            .to_string(),
        );
    }
    match reply_rx.recv_timeout(Duration::from_millis(7000)) {
        Ok(Ok(result)) => Some(serde_json::json!({ "id": id, "result": result }).to_string()),
        Ok(Err(message)) => {
            Some(serde_json::json!({ "id": id, "error": { "message": message } }).to_string())
        }
        Err(_) => Some(
            serde_json::json!({
                "id": id,
                "error": { "message": "Timed out executing MCP call on desktop board" }
            })
            .to_string(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn rfc6455_accept_vector_matches() {
        // RFC 6455 Section 1.3 test vector
        assert_eq!(
            ws_accept_for_key("dGhlIHNhbXBsZSBub25jZQ=="),
            "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
        );
    }

    #[test]
    fn bridges_hello_and_rpc_roundtrip() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let url = format!("ws://127.0.0.1:{port}/ws");

        let server_thread = thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let mut buf = [0u8; 2048];
            let n = sock.read(&mut buf).unwrap();
            let req = String::from_utf8_lossy(&buf[..n]);
            let key = req
                .lines()
                .find_map(|l| {
                    let (k, v) = l.split_once(':')?;
                    k.trim()
                        .eq_ignore_ascii_case("sec-websocket-key")
                        .then(|| v.trim().to_string())
                })
                .expect("sec-websocket-key");
            let accept = ws_accept_for_key(&key);
            let resp = format!(
                "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
            );
            sock.write_all(resp.as_bytes()).unwrap();

            // Read hello frame from client
            let mut in_buf = Vec::new();
            let mut tmp = [0u8; 1024];
            let hello = loop {
                let r = sock.read(&mut tmp).unwrap();
                in_buf.extend_from_slice(&tmp[..r]);
                if let Some(f) = decode_next_frame(&mut in_buf) {
                    break String::from_utf8(f.payload).unwrap();
                }
            };
            let hello_val: serde_json::Value = serde_json::from_str(&hello).unwrap();
            assert_eq!(hello_val["type"], "hello");
            assert_eq!(hello_val["title"], "Desktop Test");

            // Send unmasked server text frame asking `get_view_prefs`
            let req_json = serde_json::json!({
                "id": 1,
                "method": "get_view_prefs",
                "params": {}
            })
            .to_string();
            let payload = req_json.as_bytes();
            let mut srv_frame = vec![0x81u8, payload.len() as u8];
            srv_frame.extend_from_slice(payload);
            sock.write_all(&srv_frame).unwrap();

            let reply = loop {
                if let Some(f) = decode_next_frame(&mut in_buf) {
                    break String::from_utf8(f.payload).unwrap();
                }
                let r = sock.read(&mut tmp).unwrap();
                in_buf.extend_from_slice(&tmp[..r]);
            };
            let reply_val: serde_json::Value = serde_json::from_str(&reply).unwrap();
            assert_eq!(reply_val["id"], 1);
            assert_eq!(reply_val["result"]["scale"], 1.25);
        });

        let mut bridge = McpBridgeHandle::start_with_url(url, "Desktop Test".to_string());
        let deadline = Instant::now() + Duration::from_secs(3);
        let call = loop {
            if let Some(c) = bridge.try_recv() {
                break c;
            }
            assert!(Instant::now() < deadline, "timed out waiting for RPC call");
            thread::sleep(Duration::from_millis(10));
        };
        assert_eq!(call.method, "get_view_prefs");
        call.reply(Ok(serde_json::json!({ "scale": 1.25 })));
        server_thread.join().unwrap();
        bridge.stop();
    }
}
