//! LAN-only desktop remote control server + lightweight Android client.
//!
//! Security model:
//! - Every accepted TCP/UDP peer is checked with `is_allowed_lan_ip` before any
//!   bytes are processed. Public addresses are dropped immediately.
//! - Every API endpoint requires the random desktop pairing PIN/token.
//! - Requests are bounded (headers, body, timeouts); malformed input never
//!   panics or blocks playback.
//! - No UPnP, no port forwarding, no cloud relay, no external traffic.

use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, UdpSocket};

pub const DEFAULT_PORT: u16 = 47821;
pub const DISCOVERY_PORT: u16 = 47822;
const MAX_HEADER_BYTES: usize = 8192;
const MAX_BODY_BYTES: usize = 8192;
const CLIENT_TTL: Duration = Duration::from_secs(6);
const DISCOVERY_PROBE: &[u8] = b"AURORA_DISCOVER_V1";

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct RemoteLyricLine {
    pub time: f64,
    pub end_time: f64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct RemoteTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: u64,
    pub artwork_rev: u64,
    pub has_artwork: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct RemoteSnapshot {
    pub server_name: String,
    pub version: String,
    pub track: Option<RemoteTrack>,
    pub playing: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub shuffle: bool,
    pub repeat: String,
    pub volume: f32,
    pub lyrics_available: bool,
    pub lyrics_synced: bool,
    pub lyrics: Vec<RemoteLyricLine>,
    pub artwork_rev: u64,
    pub updated_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteControlRequest {
    pub command: String,
    #[serde(default)]
    pub value: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiscoveredPc {
    pub name: String,
    pub address: String,
    pub port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct ServerStatus {
    pub enabled: bool,
    pub address: Option<String>,
    pub port: u16,
    pub pin: String,
    pub connected_clients: usize,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RemoteCommand {
    Play,
    Pause,
    Toggle,
    Next,
    Previous,
    Seek(f64),
    Shuffle,
    CycleRepeat,
    Volume(f32),
}

/// Strict LAN/localhost peer filter.
pub fn is_allowed_lan_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback() || v4.is_private() || v4.is_link_local()
        }
        IpAddr::V6(v6) => match IpAddr::V6(v6).to_canonical() {
            IpAddr::V4(mapped) => is_allowed_lan_ip(IpAddr::V4(mapped)),
            IpAddr::V6(v6) => {
                if v6.is_loopback() {
                    return true;
                }
                let first = v6.segments()[0];
                // IPv6 ULA fc00::/7 and link-local fe80::/10.
                (first & 0xfe00) == 0xfc00 || (first & 0xffc0) == 0xfe80
            }
        },
    }
}

fn generate_pin() -> String {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    format!("{:06}", rng.gen_range(0..1_000_000u32))
}

fn local_lan_ip() -> IpAddr {
    let socket = match std::net::UdpSocket::bind(("0.0.0.0", 0)) {
        Ok(socket) => socket,
        Err(_) => return IpAddr::V4(Ipv4Addr::LOCALHOST),
    };
    // UDP connect only selects a route; it sends no packet and contacts nobody.
    if socket.connect(("192.0.2.1", 9)).is_ok() {
        if let Ok(addr) = socket.local_addr() {
            let ip = addr.ip();
            if !ip.is_unspecified() {
                return ip;
            }
        }
    }
    IpAddr::V4(Ipv4Addr::LOCALHOST)
}

pub fn encode_rgba_png(width: u32, height: u32, pixels: &[u8]) -> Option<Vec<u8>> {
    let image = image::RgbaImage::from_raw(width, height, pixels.to_vec())?;
    let mut cursor = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(image)
        .write_to(&mut cursor, image::ImageFormat::Png)
        .ok()?;
    Some(cursor.into_inner())
}

struct ServerInner {
    status: Mutex<ServerStatus>,
    snapshot: Mutex<RemoteSnapshot>,
    artwork: Mutex<Option<(u64, Vec<u8>, String)>>,
    commands: Mutex<VecDeque<RemoteCommand>>,
    clients: Mutex<HashMap<IpAddr, Instant>>,
    shutdown: Mutex<Option<tokio::sync::watch::Sender<bool>>>,
    running: AtomicBool,
}

#[derive(Clone)]
pub struct RemoteServerHandle {
    inner: Arc<ServerInner>,
}

impl Default for RemoteServerHandle {
    fn default() -> Self {
        Self::new()
    }
}

impl RemoteServerHandle {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(ServerInner {
                status: Mutex::new(ServerStatus {
                    enabled: false,
                    ..Default::default()
                }),
                snapshot: Mutex::new(RemoteSnapshot {
                    server_name: "AuroraMP".to_string(),
                    version: crate::theme::APP_VERSION.to_string(),
                    ..Default::default()
                }),
                artwork: Mutex::new(None),
                commands: Mutex::new(VecDeque::new()),
                clients: Mutex::new(HashMap::new()),
                shutdown: Mutex::new(None),
                running: AtomicBool::new(false),
            }),
        }
    }

    pub fn status(&self) -> ServerStatus {
        let mut status = self
            .inner
            .status
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let now = Instant::now();
        let mut clients = self.inner.clients.lock().unwrap_or_else(|e| e.into_inner());
        clients.retain(|_, seen| now.saturating_duration_since(*seen) <= CLIENT_TTL);
        status.connected_clients = clients.len();
        status
    }

    pub fn start(&self, port: u16) -> Result<ServerStatus, String> {
        self.start_inner(IpAddr::V4(Ipv4Addr::UNSPECIFIED), port, true)
    }

    /// Loopback/ephemeral test entry point.
    pub fn start_for_test(&self, ip: IpAddr) -> Result<ServerStatus, String> {
        self.start_inner(ip, 0, false)
    }

    fn start_inner(
        &self,
        bind_ip: IpAddr,
        port: u16,
        enable_discovery: bool,
    ) -> Result<ServerStatus, String> {
        let mut status = self.inner.status.lock().unwrap_or_else(|e| e.into_inner());
        if self.inner.running.load(Ordering::SeqCst) {
            return Ok(status.clone());
        }
        let pin = if status.pin.len() == 6 {
            status.pin.clone()
        } else {
            generate_pin()
        };
        let listener = std::net::TcpListener::bind(SocketAddr::new(bind_ip, port))
            .map_err(|error| {
                status.error = Some(format!("Could not bind LAN remote port: {error}"));
                status.error.clone().unwrap_or_default()
            })?;
        let actual_port = listener
            .local_addr()
            .map(|addr| addr.port())
            .unwrap_or(port);
        listener.set_nonblocking(true).ok();
        let advertised_ip = if bind_ip.is_unspecified() {
            local_lan_ip()
        } else {
            bind_ip
        };
        let discovery_socket = if enable_discovery {
            let socket = std::net::UdpSocket::bind(("0.0.0.0", DISCOVERY_PORT))
                .map_err(|_| ())
                .ok();
            if let Some(socket) = &socket {
                socket.set_nonblocking(true).ok();
                socket.set_broadcast(true).ok();
            }
            socket
        } else {
            None
        };
        let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        *self.inner.shutdown.lock().unwrap_or_else(|e| e.into_inner()) = Some(shutdown_tx);
        self.inner.running.store(true, Ordering::SeqCst);
        status.enabled = true;
        status.port = actual_port;
        status.pin = pin;
        status.address = Some(format!("{advertised_ip}:{actual_port}"));
        status.error = None;
        status.connected_clients = 0;
        let out_status = status.clone();
        drop(status);

        let inner = Arc::clone(&self.inner);
        let advertised = advertised_ip;
        let _ = std::thread::Builder::new()
            .name("aurora-lan-remote".to_string())
            .spawn(move || {
                let runtime = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(runtime) => runtime,
                    Err(error) => {
                        log::error!("LAN remote runtime failed: {error}");
                        inner.running.store(false, Ordering::SeqCst);
                        return;
                    }
                };
                runtime.block_on(async move {
                    let listener = match TcpListener::from_std(listener) {
                        Ok(listener) => listener,
                        Err(error) => {
                            log::error!("LAN remote listener failed: {error}");
                            inner.running.store(false, Ordering::SeqCst);
                            return;
                        }
                    };
                    let mut shutdown = shutdown_rx;
                    let discovery_task = discovery_socket.map(|socket| {
                        let inner = Arc::clone(&inner);
                        let mut rx = shutdown.clone();
                        let advertised = advertised;
                        tokio::spawn(async move {
                            let socket = match UdpSocket::from_std(socket) {
                                Ok(socket) => socket,
                                Err(_) => return,
                            };
                            let mut buffer = [0u8; 512];
                            loop {
                                tokio::select! {
                                    _ = rx.changed() => {
                                        if *rx.borrow() { break; }
                                    }
                                    received = socket.recv_from(&mut buffer) => {
                                        let Ok((len, peer)) = received else { continue };
                                        if !is_allowed_lan_ip(peer.ip()) {
                                            continue;
                                        }
                                        if &buffer[..len] != DISCOVERY_PROBE {
                                            continue;
                                        }
                                        let status = inner.status.lock().unwrap_or_else(|e| e.into_inner()).clone();
                                        let reply = DiscoveredPc {
                                            name: "AuroraMP".to_string(),
                                            address: advertised.to_string(),
                                            port: status.port,
                                        };
                                        if let Ok(bytes) = serde_json::to_vec(&reply) {
                                            let _ = socket.send_to(&bytes, peer).await;
                                        }
                                    }
                                }
                            }
                        })
                    });
                    loop {
                        tokio::select! {
                            _ = shutdown.changed() => {
                                if *shutdown.borrow() { break; }
                            }
                            accepted = listener.accept() => {
                                match accepted {
                                    Ok((stream, peer)) => {
                                        if !is_allowed_lan_ip(peer.ip()) {
                                            // Immediately reject non-LAN peers.
                                            drop(stream);
                                            continue;
                                        }
                                        let inner = Arc::clone(&inner);
                                        tokio::spawn(async move {
                                            let _ = handle_connection(inner, stream, peer).await;
                                        });
                                    }
                                    Err(_) => {
                                        tokio::time::sleep(Duration::from_millis(40)).await;
                                    }
                                }
                            }
                        }
                    }
                    if let Some(task) = discovery_task {
                        task.abort();
                    }
                    inner.running.store(false, Ordering::SeqCst);
                });
            });
        Ok(out_status)
    }

    pub fn stop(&self) {
        let sender = self
            .inner
            .shutdown
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if let Some(sender) = sender {
            let _ = sender.send(true);
        }
        self.inner.running.store(false, Ordering::SeqCst);
        self.inner.clients.lock().unwrap_or_else(|e| e.into_inner()).clear();
        let mut status = self.inner.status.lock().unwrap_or_else(|e| e.into_inner());
        status.enabled = false;
        status.address = None;
        status.connected_clients = 0;
    }

    pub fn regenerate_pin(&self) -> String {
        let pin = generate_pin();
        let mut status = self.inner.status.lock().unwrap_or_else(|e| e.into_inner());
        status.pin = pin.clone();
        pin
    }

    pub fn set_snapshot(&self, snapshot: RemoteSnapshot) {
        *self.inner.snapshot.lock().unwrap_or_else(|e| e.into_inner()) = snapshot;
    }

    pub fn set_artwork(&self, rev: u64, bytes: Option<Vec<u8>>, content_type: &str) {
        let mut artwork = self.inner.artwork.lock().unwrap_or_else(|e| e.into_inner());
        *artwork = bytes.map(|bytes| (rev, bytes, content_type.to_string()));
    }

    pub fn drain_commands(&self) -> Vec<RemoteCommand> {
        let mut queue = self.inner.commands.lock().unwrap_or_else(|e| e.into_inner());
        queue.drain(..).collect()
    }

    fn token_matches(&self, token: &str) -> bool {
        let pin = self.inner.status.lock().unwrap_or_else(|e| e.into_inner()).pin.clone();
        let a = pin.as_bytes();
        let b = token.as_bytes();
        if a.len() != b.len() || a.is_empty() {
            return false;
        }
        let mut diff = 0u8;
        for (x, y) in a.iter().zip(b.iter()) {
            diff |= x ^ y;
        }
        diff == 0
    }

    fn record_client(&self, ip: IpAddr) {
        self.inner
            .clients
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(ip, Instant::now());
    }
}

struct ParsedRequest {
    method: String,
    path: String,
    query: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

async fn read_http_request(
    stream: &mut tokio::net::TcpStream,
) -> Result<ParsedRequest, u16> {
    let mut buffer = Vec::with_capacity(1024);
    let mut temp = [0u8; 1024];
    let header_end = loop {
        if let Some(pos) = buffer.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos;
        }
        if buffer.len() >= MAX_HEADER_BYTES {
            return Err(431);
        }
        let read = tokio::time::timeout(Duration::from_secs(5), stream.read(&mut temp))
            .await
            .map_err(|_| 408u16)?
            .map_err(|_| 400u16)?;
        if read == 0 {
            return Err(400);
        }
        buffer.extend_from_slice(&temp[..read]);
    };
    let head = String::from_utf8_lossy(&buffer[..header_end]).to_string();
    let mut lines = head.split("\r\n");
    let request_line = lines.next().ok_or(400u16)?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().ok_or(400u16)?.to_string();
    let target = parts.next().ok_or(400u16)?;
    let _version = parts.next().ok_or(400u16)?;
    let (path, query) = target
        .split_once('?')
        .map(|(p, q)| (p.to_string(), q.to_string()))
        .unwrap_or_else(|| (target.to_string(), String::new()));
    let mut headers = HashMap::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        if let Some((name, value)) = line.split_once(':') {
            headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_string());
        }
    }
    let content_length = headers
        .get("content-length")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(0);
    if content_length > MAX_BODY_BYTES {
        return Err(413);
    }
    let mut body = buffer[header_end + 4..].to_vec();
    if body.len() > content_length {
        body.truncate(content_length);
    }
    while body.len() < content_length {
        let read = tokio::time::timeout(Duration::from_secs(5), stream.read(&mut temp))
            .await
            .map_err(|_| 408u16)?
            .map_err(|_| 400u16)?;
        if read == 0 {
            return Err(400);
        }
        let remaining = content_length - body.len();
        body.extend_from_slice(&temp[..read.min(remaining)]);
    }
    Ok(ParsedRequest {
        method,
        path,
        query,
        headers,
        body,
    })
}

fn query_token(query: &str) -> Option<String> {
    for pair in query.split('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        if key == "token" {
            let decoded = value.replace('+', " ");
            return urlencoding::decode(&decoded).ok().map(|v| v.into_owned());
        }
    }
    None
}

fn request_token(request: &ParsedRequest) -> Option<String> {
    if let Some(token) = query_token(&request.query) {
        return Some(token);
    }
    request
        .headers
        .get("authorization")
        .and_then(|value| value.strip_prefix("Bearer ").or_else(|| value.strip_prefix("bearer ")))
        .map(|value| value.trim().to_string())
}

async fn write_response(
    stream: &mut tokio::net::TcpStream,
    status: u16,
    content_type: &str,
    body: &[u8],
) {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        413 => "Payload Too Large",
        431 => "Request Header Fields Too Large",
        _ => "Error",
    };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n",
        body.len()
    );
    let _ = tokio::time::timeout(Duration::from_secs(2), async {
        let _ = stream.write_all(head.as_bytes()).await;
        let _ = stream.write_all(body).await;
        let _ = stream.shutdown().await;
    })
    .await;
}

async fn handle_connection(
    inner: Arc<ServerInner>,
    mut stream: tokio::net::TcpStream,
    peer: SocketAddr,
) -> Result<(), ()> {
    let handle = RemoteServerHandle { inner };
    let request = match read_http_request(&mut stream).await {
        Ok(request) => request,
        Err(status) => {
            write_response(&mut stream, status, "application/json", b"{\"error\":\"bad request\"}").await;
            return Ok(());
        }
    };
    let token = request_token(&request).unwrap_or_default();
    if !handle.token_matches(&token) {
        log::warn!("LAN remote rejected unauthorized request from {peer} to {}", request.path);
        write_response(&mut stream, 401, "application/json", b"{\"error\":\"unauthorized\"}").await;
        return Ok(());
    }
    handle.record_client(peer.ip());
    match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/api/ping") => {
            let body = json!({
                "ok": true,
                "name": "AuroraMP",
                "version": crate::theme::APP_VERSION,
            })
            .to_string();
            write_response(&mut stream, 200, "application/json", body.as_bytes()).await;
        }
        ("GET", "/api/state") => {
            let snapshot = handle
                .inner
                .snapshot
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            let body = serde_json::to_vec(&snapshot).unwrap_or_else(|_| b"{}".to_vec());
            write_response(&mut stream, 200, "application/json", &body).await;
        }
        ("GET", "/api/artwork") => {
            let artwork = handle.inner.artwork.lock().unwrap_or_else(|e| e.into_inner()).clone();
            match artwork {
                Some((_rev, bytes, content_type)) => {
                    write_response(&mut stream, 200, &content_type, &bytes).await;
                }
                None => {
                    write_response(&mut stream, 404, "application/json", b"{\"error\":\"no artwork\"}").await;
                }
            }
        }
        ("POST", "/api/control") => {
            let parsed: RemoteControlRequest = match serde_json::from_slice(&request.body) {
                Ok(parsed) => parsed,
                Err(_) => {
                    write_response(&mut stream, 400, "application/json", b"{\"error\":\"invalid json\"}").await;
                    return Ok(());
                }
            };
            let command = match parse_control(&parsed) {
                Ok(command) => command,
                Err(error) => {
                    let body = json!({"ok": false, "error": error}).to_string();
                    write_response(&mut stream, 400, "application/json", body.as_bytes()).await;
                    return Ok(());
                }
            };
            handle
                .inner
                .commands
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push_back(command);
            write_response(&mut stream, 200, "application/json", b"{\"ok\":true}").await;
        }
        (_, "/api/ping") | (_, "/api/state") | (_, "/api/artwork") | (_, "/api/control") => {
            write_response(&mut stream, 405, "application/json", b"{\"error\":\"method not allowed\"}").await;
        }
        _ => {
            write_response(&mut stream, 404, "application/json", b"{\"error\":\"not found\"}").await;
        }
    }
    Ok(())
}

fn parse_control(request: &RemoteControlRequest) -> Result<RemoteCommand, String> {
    let value_f64 = || {
        request
            .value
            .as_ref()
            .and_then(Value::as_f64)
            .ok_or_else(|| "missing numeric value".to_string())
    };
    match request.command.as_str() {
        "play" => Ok(RemoteCommand::Play),
        "pause" => Ok(RemoteCommand::Pause),
        "toggle" => Ok(RemoteCommand::Toggle),
        "next" => Ok(RemoteCommand::Next),
        "prev" | "previous" => Ok(RemoteCommand::Previous),
        "seek" => Ok(RemoteCommand::Seek(value_f64()?.max(0.0))),
        "shuffle" => Ok(RemoteCommand::Shuffle),
        "repeat" => Ok(RemoteCommand::CycleRepeat),
        "volume" => Ok(RemoteCommand::Volume(value_f64()?.clamp(0.0, 1.0) as f32)),
        other => Err(format!("unknown command: {other}")),
    }
}

// ---------------------------------------------------------------------------
// Client helpers (Android PC Remote)
// ---------------------------------------------------------------------------

pub fn normalize_base_url(address: &str) -> String {
    let trimmed = address.trim().trim_end_matches('/');
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        format!("http://{trimmed}")
    }
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(3))
        .build()
        .map_err(|error| format!("Could not initialize HTTP client: {error}"))
}

fn error_chain(error: &(dyn std::error::Error + 'static)) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut source = error.source();
    while let Some(err) = source {
        let text = err.to_string();
        let trimmed = text.trim();
        if !trimmed.is_empty() && !parts.iter().any(|part| part == trimmed) {
            parts.push(trimmed.to_string());
        }
        source = err.source();
    }
    parts.join(" -> ")
}

fn describe_request_error(error: &reqwest::Error) -> String {
    let detail = error_chain(error);
    let lower = detail.to_ascii_lowercase();
    if lower.contains("operation not permitted")
        || lower.contains("permission denied")
        || lower.contains("eacces")
        || lower.contains("eperm")
    {
        return "Local network permission denied — allow Local Network access for AuroraMP in Android Settings, then retry.".to_string();
    }
    if error.is_timeout() {
        return "Timed out — check the PC firewall and router AP isolation on this Wi-Fi network.".to_string();
    }
    if error.is_connect() {
        if lower.contains("connection refused") {
            return "Connection refused — make sure AuroraMP on the PC has LAN Remote Control enabled and port 47821 is allowed by the firewall.".to_string();
        }
        return if detail.is_empty() {
            "Connection failed — check IP:PORT, PC firewall, and router AP isolation.".to_string()
        } else {
            format!("Connection failed — check IP:PORT, firewall, and AP isolation ({detail}).")
        };
    }
    if error.is_decode() || error.is_body() {
        return if detail.is_empty() {
            "Invalid response from the PC.".to_string()
        } else {
            format!("Invalid response from the PC ({detail}).")
        };
    }
    if detail.is_empty() {
        "PC unreachable.".to_string()
    } else {
        format!("PC unreachable ({detail}).")
    }
}

pub async fn ping(address: &str, pin: &str) -> Result<(), String> {
    let base = normalize_base_url(address);
    let url = format!("{base}/api/ping?token={}", urlencoding::encode(pin.trim()));
    let response = client()?
        .get(&url)
        .send()
        .await
        .map_err(|error| {
            let message = describe_request_error(&error);
            log::warn!("LAN remote ping to {base} failed: {message}");
            message
        })?;
    if response.status() == reqwest::StatusCode::UNAUTHORIZED {
        return Err("Pairing PIN rejected by PC.".to_string());
    }
    if !response.status().is_success() {
        return Err(format!("PC returned HTTP {}", response.status()));
    }
    let value: Value = response.json().await.map_err(|error| error.to_string())?;
    if value.get("ok").and_then(Value::as_bool) == Some(true) {
        Ok(())
    } else {
        Err("Unexpected ping response from PC.".to_string())
    }
}

pub async fn fetch_state(address: &str, pin: &str) -> Result<RemoteSnapshot, String> {
    let base = normalize_base_url(address);
    let url = format!("{base}/api/state?token={}", urlencoding::encode(pin.trim()));
    let response = client()?
        .get(&url)
        .send()
        .await
        .map_err(|error| {
            let message = describe_request_error(&error);
            log::warn!("LAN remote state fetch from {base} failed: {message}");
            message
        })?;
    if response.status() == reqwest::StatusCode::UNAUTHORIZED {
        return Err("Pairing PIN rejected by PC.".to_string());
    }
    if !response.status().is_success() {
        return Err(format!("PC returned HTTP {}", response.status()));
    }
    response
        .json::<RemoteSnapshot>()
        .await
        .map_err(|error| format!("Invalid state from PC: {error}"))
}

pub async fn fetch_artwork(address: &str, pin: &str) -> Result<Vec<u8>, String> {
    let base = normalize_base_url(address);
    let url = format!("{base}/api/artwork?token={}", urlencoding::encode(pin.trim()));
    let response = client()?
        .get(&url)
        .send()
        .await
        .map_err(|error| {
            let message = describe_request_error(&error);
            log::warn!("LAN remote artwork fetch from {base} failed: {message}");
            message
        })?;
    if !response.status().is_success() {
        return Err(format!("Artwork HTTP {}", response.status()));
    }
    response
        .bytes()
        .await
        .map(|bytes| bytes.to_vec())
        .map_err(|error| error.to_string())
}

pub async fn send_command(
    address: &str,
    pin: &str,
    command: &str,
    value: Option<Value>,
) -> Result<(), String> {
    let base = normalize_base_url(address);
    let url = format!("{base}/api/control?token={}", urlencoding::encode(pin.trim()));
    let payload = json!({ "command": command, "value": value });
    let response = client()?
        .post(&url)
        .json(&payload)
        .send()
        .await
        .map_err(|error| {
            let message = describe_request_error(&error);
            log::warn!("LAN remote command {command} to {base} failed: {message}");
            message
        })?;
    if response.status() == reqwest::StatusCode::UNAUTHORIZED {
        return Err("Pairing PIN rejected by PC.".to_string());
    }
    if !response.status().is_success() {
        return Err(format!("PC returned HTTP {}", response.status()));
    }
    Ok(())
}

pub async fn discover_pcs(timeout: Duration) -> Vec<DiscoveredPc> {
    let socket = match UdpSocket::bind(("0.0.0.0", 0)).await {
        Ok(socket) => socket,
        Err(_) => return Vec::new(),
    };
    let _ = socket.set_broadcast(true);
    let _ = socket
        .send_to(DISCOVERY_PROBE, ("255.255.255.255", DISCOVERY_PORT))
        .await;
    let _ = socket
        .send_to(DISCOVERY_PROBE, ("127.0.0.1", DISCOVERY_PORT))
        .await;
    let deadline = tokio::time::Instant::now() + timeout;
    let mut found: Vec<DiscoveredPc> = Vec::new();
    let mut buffer = [0u8; 1024];
    loop {
        let now = tokio::time::Instant::now();
        if now >= deadline {
            break;
        }
        match tokio::time::timeout(deadline - now, socket.recv_from(&mut buffer)).await {
            Ok(Ok((len, peer))) => {
                if let Ok(mut pc) = serde_json::from_slice::<DiscoveredPc>(&buffer[..len]) {
                    // The reply's source address is always reachable from this device,
                    // even if the PC advertised a different interface.
                    pc.address = peer.ip().to_string();
                    if !found.iter().any(|existing| {
                        existing.address == pc.address && existing.port == pc.port
                    }) {
                        found.push(pc);
                    }
                }
            }
            _ => break,
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(value: &str) -> IpAddr {
        value.parse().expect("valid ip")
    }

    #[test]
    fn lan_filter_rejects_public_and_accepts_private_and_loopback() {
        for public in [
            "8.8.8.8",
            "1.1.1.1",
            "203.0.113.5",
            "172.32.0.1",
            "192.169.1.1",
            "11.0.0.1",
            "2606:4700:4700::1111",
            "2001:4860:4860::8888",
            "fec0::1",
            "::ffff:8.8.8.8",
            "::ffff:1.1.1.1",
        ] {
            assert!(!is_allowed_lan_ip(ip(public)), "must reject {public}");
        }
        for allowed in [
            "127.0.0.1",
            "::1",
            "10.0.0.5",
            "10.255.255.254",
            "172.16.0.1",
            "172.31.255.254",
            "192.168.0.1",
            "192.168.255.254",
            "169.254.1.20",
            "fe80::1",
            "fd00::1",
            "fc00::abcd",
            "::ffff:192.168.18.47",
            "::ffff:192.168.1.12",
            "::ffff:10.0.0.8",
            "::ffff:127.0.0.1",
        ] {
            assert!(is_allowed_lan_ip(ip(allowed)), "must accept {allowed}");
        }
    }

    #[tokio::test]
    async fn loopback_server_requires_pin_and_dispatches_commands() {
        let server = RemoteServerHandle::new();
        let status = server.start_for_test(ip("127.0.0.1")).expect("start server");
        assert!(status.enabled);
        let address = status.address.expect("address");
        let pin = status.pin;
        assert_eq!(pin.len(), 6);
        assert!(ping(&address, "000000").await.is_err());
        ping(&address, &pin).await.expect("ping with pin");
        let snapshot = RemoteSnapshot {
            server_name: "AuroraMP".to_string(),
            version: "test".to_string(),
            playing: true,
            position_ms: 1234,
            duration_ms: 5000,
            volume: 0.7,
            ..Default::default()
        };
        server.set_snapshot(snapshot.clone());
        let remote = fetch_state(&address, &pin).await.expect("state");
        assert_eq!(remote.position_ms, 1234);
        assert!(remote.playing);
        send_command(&address, &pin, "pause", None).await.expect("pause");
        send_command(&address, &pin, "seek", Some(json!(42.5))).await.expect("seek");
        let commands = server.drain_commands();
        assert_eq!(commands, vec![RemoteCommand::Pause, RemoteCommand::Seek(42.5)]);
        let new_pin = server.regenerate_pin();
        assert_ne!(new_pin, pin);
        assert!(ping(&address, &pin).await.is_err());
        server.stop();
        assert!(!server.status().enabled);
    }
}
