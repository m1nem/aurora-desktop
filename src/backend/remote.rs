//! LAN-only desktop remote control server + lightweight Android client.
//!
//! Security model:
//! - Every accepted TCP/UDP peer is checked with `is_allowed_lan_ip` before any
//!   bytes are processed. Public addresses are dropped immediately.
//! - Every request is accepted only from a LAN peer allowlisted above; no PIN
//!   is required because the user explicitly enabled LAN Remote on this network.
//! - Requests are bounded (headers, body, timeouts); malformed input never
//!   panics or blocks playback.
//! - No UPnP, no port forwarding, no cloud relay, no external traffic.

use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, UdpSocket};

pub const DEFAULT_PORT: u16 = 47821;
pub const DISCOVERY_PORT: u16 = 47822;
const MAX_HEADER_BYTES: usize = 8192;
const MAX_BODY_BYTES: usize = 32 * 1024;
pub const MAX_LOCAL_UPLOAD_BYTES: u64 = 100 * 1024 * 1024;
pub const MAX_REMOTE_CACHE_BYTES: u64 = 400 * 1024 * 1024;
pub const REMOTE_CACHE_MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60);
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
    #[serde(default)]
    pub hostname: String,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub queue: Vec<RemoteQueueEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct RemoteLibraryEntry {
    pub id: String,
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub album: Option<String>,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct RemotePlaylistEntry {
    pub id: String,
    pub name: String,
    pub track_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct RemoteQueueEntry {
    pub entry_id: String,
    pub track_id: String,
    pub title: String,
    pub artist: String,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct RemotePlaylistEntryRef {
    #[serde(default)]
    pub track_id: String,
    #[serde(default)]
    pub entry_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub album: Option<String>,
    #[serde(default)]
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct LocalUploadCheck {
    pub exists: bool,
    pub library: bool,
    pub cached: bool,
}

#[derive(Debug, Clone)]
pub struct LocalUploadMeta {
    pub track_id: String,
    pub hash: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: u64,
    pub mode: String,
}

#[derive(Debug, Clone)]
struct CachedLocal {
    path: PathBuf,
    meta: LocalUploadMeta,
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
    #[serde(default)]
    pub hostname: String,
    pub address: String,
    pub port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct ServerStatus {
    pub enabled: bool,
    pub address: Option<String>,
    pub hostname: String,
    pub port: u16,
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
    PlayTrackId(String),
    PlayNextId(String),
    EnqueueId(String),
    PlayPlaylistId(String),
    ShufflePlaylistId(String),
    PlayPlaylistTrackId {
        playlist_id: String,
        entry_id: String,
        track_id: Option<String>,
    },
    PlayPlaylistPayload {
        playlist_id: String,
        playlist_name: String,
        shuffle: bool,
        entries: Vec<RemotePlaylistEntryRef>,
        start_entry_id: Option<String>,
        start_index: usize,
    },
    RemoveQueueIndex(usize),
    ClearQueue,
    PlayYoutube {
        id: String,
        title: String,
        artist: String,
        duration_ms: u64,
        thumbnail: String,
    },
    PlayLocal {
        path: String,
        track_id: String,
        hash: String,
        title: String,
        artist: String,
        album: Option<String>,
        duration_ms: u64,
        mode: String,
    },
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

/// Sanitizes an OS hostname for display and LAN discovery JSON.
pub fn sanitize_hostname(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
        .take(63)
        .collect();
    let trimmed = cleaned.trim_matches('.');
    if trimmed.is_empty() {
        "AuroraMP".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Reads the real OS hostname at runtime without extra dependencies.
pub fn detect_hostname() -> String {
    let mut candidates: Vec<String> = Vec::new();
    #[cfg(target_os = "linux")]
    if let Ok(value) = std::fs::read_to_string("/proc/sys/kernel/hostname") {
        candidates.push(value);
    }
    if let Ok(value) = std::fs::read_to_string("/etc/hostname") {
        candidates.push(value);
    }
    for key in ["HOSTNAME", "COMPUTERNAME"] {
        if let Ok(value) = std::env::var(key) {
            candidates.push(value);
        }
    }
    for raw in candidates {
        let sanitized = sanitize_hostname(&raw);
        if sanitized != "AuroraMP" {
            return sanitized;
        }
    }
    "AuroraMP".to_string()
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

/// Validates a client-supplied filename/content-type pair and returns a safe
/// extension for cache files. We never use the client filename as a path; only
/// this whitelisted extension is appended to a generated cache filename.
pub fn sanitize_audio_extension(filename: &str, content_type: &str) -> Option<&'static str> {
    let ct = content_type.trim().to_ascii_lowercase();
    if !ct.is_empty()
        && !ct.starts_with("audio/")
        && !ct.starts_with("application/octet-stream")
        && !ct.starts_with("video/webm")
    {
        return None;
    }
    let name = filename.rsplit(['/', '\\']).next().unwrap_or(filename);
    let ext = name.rsplit_once('.').map(|(_, ext)| ext.to_ascii_lowercase())?;
    match ext.as_str() {
        "mp3" => Some("mp3"),
        "wav" => Some("wav"),
        "m4a" => Some("m4a"),
        "flac" => Some("flac"),
        "ogg" => Some("ogg"),
        "opus" => Some("opus"),
        "aac" => Some("aac"),
        "webm" => Some("webm"),
        "mp4" => Some("mp4"),
        _ => None,
    }
}

pub fn sanitized_cache_filename(hash: &str, track_id: &str, ext: &str) -> String {
    let mut base: String = hash
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(32)
        .collect();
    if base.is_empty() {
        base = track_id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .take(24)
            .collect();
    }
    if base.is_empty() {
        base = uuid::Uuid::new_v4().simple().to_string();
    }
    format!("{base}.{ext}")
}

pub fn audio_content_type_for_ext(ext: &str) -> &'static str {
    match ext {
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "m4a" | "mp4" => "audio/mp4",
        "flac" => "audio/flac",
        "ogg" => "audio/ogg",
        "opus" => "audio/opus",
        "aac" => "audio/aac",
        "webm" => "audio/webm",
        _ => "application/octet-stream",
    }
}

/// Removes expired cache files and trims the directory to `max_total` bytes,
/// never touching `keep`. Returns the number of removed files.
pub fn cleanup_remote_cache(
    dir: &Path,
    now: SystemTime,
    max_age: Duration,
    max_total: u64,
    keep: Option<&Path>,
) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut files: Vec<(PathBuf, SystemTime, u64)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if keep == Some(path.as_path()) {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        files.push((path, modified, meta.len()));
    }
    let mut removed = 0usize;
    let mut retained: Vec<(PathBuf, SystemTime, u64)> = Vec::new();
    for (path, modified, len) in files {
        let age = now.duration_since(modified).unwrap_or(Duration::ZERO);
        if age > max_age || path.extension().and_then(|e| e.to_str()).is_some_and(|e| e == "part") {
            if std::fs::remove_file(&path).is_ok() {
                removed += 1;
            }
        } else {
            retained.push((path, modified, len));
        }
    }
    // Oldest first removal until total <= max_total.
    retained.sort_by_key(|(_, modified, _)| *modified);
    let mut total: u64 = retained.iter().map(|(_, _, len)| *len).sum();
    for (path, _, len) in retained {
        if total <= max_total {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(len);
            removed += 1;
        }
    }
    removed
}

struct ServerInner {
    status: Mutex<ServerStatus>,
    snapshot: Mutex<RemoteSnapshot>,
    artwork: Mutex<Option<(u64, Vec<u8>, String)>>,
    commands: Mutex<VecDeque<RemoteCommand>>,
    clients: Mutex<HashMap<IpAddr, Instant>>,
    shutdown: Mutex<Option<tokio::sync::watch::Sender<bool>>>,
    running: AtomicBool,
    library: Mutex<Vec<RemoteLibraryEntry>>,
    playlists: Mutex<Vec<RemotePlaylistEntry>>,
    queue: Mutex<Vec<RemoteQueueEntry>>,
    cache_dir: Mutex<PathBuf>,
    stream_cache: Mutex<HashMap<String, CachedLocal>>,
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
                    hostname: detect_hostname(),
                    ..Default::default()
                }),
                artwork: Mutex::new(None),
                commands: Mutex::new(VecDeque::new()),
                clients: Mutex::new(HashMap::new()),
                shutdown: Mutex::new(None),
                running: AtomicBool::new(false),
                library: Mutex::new(Vec::new()),
                playlists: Mutex::new(Vec::new()),
                queue: Mutex::new(Vec::new()),
                cache_dir: Mutex::new(std::env::temp_dir().join("aurora-remote-cache")),
                stream_cache: Mutex::new(HashMap::new()),
            }),
        }
    }

    pub fn set_cache_dir(&self, path: PathBuf) {
        *self.inner.cache_dir.lock().unwrap_or_else(|e| e.into_inner()) = path;
    }

    pub fn set_catalog(
        &self,
        library: Vec<RemoteLibraryEntry>,
        playlists: Vec<RemotePlaylistEntry>,
        queue: Vec<RemoteQueueEntry>,
    ) {
        *self.inner.library.lock().unwrap_or_else(|e| e.into_inner()) = library;
        *self.inner.playlists.lock().unwrap_or_else(|e| e.into_inner()) = playlists;
        *self.inner.queue.lock().unwrap_or_else(|e| e.into_inner()) = queue;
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
        let hostname = detect_hostname();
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
        status.hostname = hostname.clone();
        status.address = Some(format!("{advertised_ip}:{actual_port}"));
        status.error = None;
        status.connected_clients = 0;
        let out_status = status.clone();
        drop(status);
        {
            let mut snapshot = self.inner.snapshot.lock().unwrap_or_else(|e| e.into_inner());
            snapshot.hostname = hostname;
        }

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
                                            hostname: status.hostname.clone(),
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

struct HttpHead {
    method: String,
    path: String,
    query: String,
    headers: HashMap<String, String>,
    content_length: usize,
    leftover: Vec<u8>,
}

async fn read_http_head(stream: &mut tokio::net::TcpStream) -> Result<HttpHead, u16> {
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
    if headers.contains_key("transfer-encoding") {
        return Err(400);
    }
    let content_length = match headers.get("content-length") {
        Some(value) => value.parse::<usize>().map_err(|_| 400u16)?,
        None => 0,
    };
    Ok(HttpHead {
        method,
        path,
        query,
        headers,
        content_length,
        leftover: buffer[header_end + 4..].to_vec(),
    })
}

async fn read_body(
    stream: &mut tokio::net::TcpStream,
    content_length: usize,
    leftover: Vec<u8>,
    max_bytes: usize,
) -> Result<Vec<u8>, u16> {
    if content_length > max_bytes {
        return Err(413);
    }
    let mut body = leftover;
    if body.len() > content_length {
        body.truncate(content_length);
    }
    let mut temp = [0u8; 1024];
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
    Ok(body)
}

fn query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        let (k, value) = pair.split_once('=').unwrap_or((pair, ""));
        if k == key {
            let decoded = value.replace('+', " ");
            return Some(
                urlencoding::decode(&decoded)
                    .map(|v| v.into_owned())
                    .unwrap_or_else(|_| decoded),
            );
        }
    }
    None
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

async fn write_json(stream: &mut tokio::net::TcpStream, status: u16, value: Value) {
    let body = serde_json::to_vec(&value).unwrap_or_else(|_| b"{}".to_vec());
    write_response(stream, status, "application/json", &body).await;
}

fn cached_local_command(cached: &CachedLocal, mode: &str) -> RemoteCommand {
    let mode = match mode {
        "next" | "enqueue" => mode.to_string(),
        _ => "play".to_string(),
    };
    RemoteCommand::PlayLocal {
        path: cached.path.to_string_lossy().to_string(),
        track_id: cached.meta.track_id.clone(),
        hash: cached.meta.hash.clone(),
        title: cached.meta.title.clone(),
        artist: cached.meta.artist.clone(),
        album: cached.meta.album.clone(),
        duration_ms: cached.meta.duration_ms,
        mode,
    }
}

async fn handle_play_local_upload(
    handle: RemoteServerHandle,
    stream: &mut tokio::net::TcpStream,
    head: HttpHead,
) -> Result<(), ()> {
    let filename = query_param(&head.query, "filename")
        .or_else(|| head.headers.get("x-aurora-filename").cloned())
        .unwrap_or_default();
    if filename.contains('/') || filename.contains('\\') || filename.contains("..") {
        write_json(stream, 400, json!({"ok": false, "error": "invalid filename"})).await;
        return Ok(());
    }
    let content_type = head
        .headers
        .get("content-type")
        .cloned()
        .unwrap_or_default();
    let Some(ext) = sanitize_audio_extension(&filename, &content_type) else {
        write_json(stream, 400, json!({"ok": false, "error": "unsupported audio type"})).await;
        return Ok(());
    };
    if head.content_length == 0 {
        write_json(stream, 400, json!({"ok": false, "error": "empty upload"})).await;
        return Ok(());
    }
    if head.content_length as u64 > MAX_LOCAL_UPLOAD_BYTES {
        write_json(stream, 413, json!({"ok": false, "error": "audio exceeds 100 MB limit"})).await;
        return Ok(());
    }
    let track_id = query_param(&head.query, "track_id").unwrap_or_default();
    let hash = query_param(&head.query, "hash").unwrap_or_default();
    if track_id.is_empty() && hash.is_empty() {
        write_json(stream, 400, json!({"ok": false, "error": "missing track id or hash"})).await;
        return Ok(());
    }
    let title = query_param(&head.query, "title")
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "Phone audio".to_string());
    let artist = query_param(&head.query, "artist").unwrap_or_default();
    let album = query_param(&head.query, "album").filter(|value| !value.trim().is_empty());
    let duration_ms = query_param(&head.query, "duration_ms")
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0);
    let mode = query_param(&head.query, "mode").unwrap_or_else(|| "play".to_string());
    let mode = match mode.as_str() {
        "next" | "enqueue" => mode,
        _ => "play".to_string(),
    };
    let meta = LocalUploadMeta {
        track_id: track_id.clone(),
        hash: hash.clone(),
        title,
        artist,
        album,
        duration_ms,
        mode,
    };
    let cache_dir = handle
        .inner
        .cache_dir
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    if let Err(error) = tokio::fs::create_dir_all(&cache_dir).await {
        log::warn!("LAN remote cache dir failed: {error}");
        write_json(stream, 500, json!({"ok": false, "error": "cache unavailable"})).await;
        return Ok(());
    }
    // Reuse an identical already-cached file without accepting new bytes.
    if !hash.is_empty() {
        let cached_hit = {
            let cache = handle.inner.stream_cache.lock().unwrap_or_else(|e| e.into_inner());
            cache.get(&hash).filter(|cached| cached.path.is_file()).cloned()
        };
        if let Some(cached) = cached_hit {
            let mutated = cached_local_command(&cached, &meta.mode);
            handle
                .inner
                .commands
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push_back(mutated);
            write_json(stream, 200, json!({"ok": true, "cached": true})).await;
            return Ok(());
        }
    }
    let final_name = sanitized_cache_filename(&hash, &track_id, ext);
    let final_path = cache_dir.join(&final_name);
    let temp_path = cache_dir.join(format!(
        ".upload-{}.part",
        uuid::Uuid::new_v4().simple()
    ));
    let write_result: Result<(), u16> = async {
        let mut file = tokio::fs::File::create(&temp_path)
            .await
            .map_err(|_| 500u16)?;
        let mut written: u64 = 0;
        let mut leftover = head.leftover;
        if leftover.len() > head.content_length {
            leftover.truncate(head.content_length);
        }
        if !leftover.is_empty() {
            file.write_all(&leftover).await.map_err(|_| 500u16)?;
            written += leftover.len() as u64;
        }
        let mut buffer = [0u8; 64 * 1024];
        while written < head.content_length as u64 {
            let remaining = head.content_length as u64 - written;
            let want = remaining.min(buffer.len() as u64) as usize;
            let read = tokio::time::timeout(Duration::from_secs(15), stream.read(&mut buffer[..want]))
                .await
                .map_err(|_| 408u16)?
                .map_err(|_| 400u16)?;
            if read == 0 {
                return Err(400);
            }
            written += read as u64;
            if written > MAX_LOCAL_UPLOAD_BYTES {
                return Err(413);
            }
            file.write_all(&buffer[..read]).await.map_err(|_| 500u16)?;
        }
        file.flush().await.map_err(|_| 500u16)?;
        file.sync_all().await.map_err(|_| 500u16)?;
        drop(file);
        tokio::fs::rename(&temp_path, &final_path)
            .await
            .map_err(|_| 500u16)?;
        Ok(())
    }
    .await;
    if let Err(status) = write_result {
        let _ = tokio::fs::remove_file(&temp_path).await;
        write_json(stream, status, json!({"ok": false, "error": "upload failed"})).await;
        return Ok(());
    }
    let keep = final_path.clone();
    let cleanup_dir = cache_dir.clone();
    let _ = tokio::task::spawn_blocking(move || {
        cleanup_remote_cache(
            &cleanup_dir,
            SystemTime::now(),
            REMOTE_CACHE_MAX_AGE,
            MAX_REMOTE_CACHE_BYTES,
            Some(keep.as_path()),
        );
    })
    .await;
    {
        let mut cache = handle.inner.stream_cache.lock().unwrap_or_else(|e| e.into_inner());
        cache.retain(|_, entry| entry.path.is_file());
        cache.insert(
            if hash.is_empty() {
                format!("id:{}", meta.track_id)
            } else {
                hash.clone()
            },
            CachedLocal {
                path: final_path.clone(),
                meta: meta.clone(),
            },
        );
    }
    let command = RemoteCommand::PlayLocal {
        path: final_path.to_string_lossy().to_string(),
        track_id: meta.track_id,
        hash: meta.hash,
        title: meta.title,
        artist: meta.artist,
        album: meta.album,
        duration_ms: meta.duration_ms,
        mode: meta.mode,
    };
    handle
        .inner
        .commands
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push_back(command);
    write_json(stream, 200, json!({"ok": true, "filename": final_name})).await;
    Ok(())
}

async fn handle_connection(
    inner: Arc<ServerInner>,
    mut stream: tokio::net::TcpStream,
    peer: SocketAddr,
) -> Result<(), ()> {
    let handle = RemoteServerHandle { inner };
    let head = match read_http_head(&mut stream).await {
        Ok(head) => head,
        Err(status) => {
            write_response(&mut stream, status, "application/json", b"{\"error\":\"bad request\"}").await;
            return Ok(());
        }
    };
    handle.record_client(peer.ip());
    if head.method == "POST" && head.path == "/api/play-local" {
        return handle_play_local_upload(handle, &mut stream, head).await;
    }
    let body = match read_body(
        &mut stream,
        head.content_length,
        head.leftover,
        MAX_BODY_BYTES,
    )
    .await
    {
        Ok(body) => body,
        Err(status) => {
            write_response(&mut stream, status, "application/json", b"{\"error\":\"bad body\"}").await;
            return Ok(());
        }
    };
    let request = ParsedRequest {
        method: head.method,
        path: head.path,
        query: head.query,
        headers: head.headers,
        body,
    };
    match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/api/ping") => {
            let hostname = handle
                .inner
                .status
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .hostname
                .clone();
            write_json(
                &mut stream,
                200,
                json!({
                    "ok": true,
                    "name": "AuroraMP",
                    "version": crate::theme::APP_VERSION,
                    "hostname": hostname,
                }),
            )
            .await;
        }
        ("GET", "/api/state") => {
            let snapshot = handle
                .inner
                .snapshot
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            write_json(&mut stream, 200, json!(snapshot)).await;
        }
        ("GET", "/api/artwork") => {
            let artwork = handle.inner.artwork.lock().unwrap_or_else(|e| e.into_inner()).clone();
            match artwork {
                Some((_rev, bytes, content_type)) => {
                    write_response(&mut stream, 200, &content_type, &bytes).await;
                }
                None => {
                    write_json(&mut stream, 404, json!({"error": "no artwork"})).await;
                }
            }
        }
        ("GET", "/api/library") => {
            let q = query_param(&request.query, "q")
                .unwrap_or_default()
                .trim()
                .to_lowercase();
            let tracks: Vec<RemoteLibraryEntry> = {
                let library = handle.inner.library.lock().unwrap_or_else(|e| e.into_inner());
                library
                    .iter()
                    .filter(|entry| {
                        q.is_empty()
                            || entry.title.to_lowercase().contains(&q)
                            || entry.artist.to_lowercase().contains(&q)
                            || entry
                                .album
                                .as_deref()
                                .map(|album| album.to_lowercase().contains(&q))
                                .unwrap_or(false)
                    })
                    .cloned()
                    .collect()
            };
            write_json(&mut stream, 200, json!({"tracks": tracks})).await;
        }
        ("GET", "/api/playlists") => {
            let playlists = handle.inner.playlists.lock().unwrap_or_else(|e| e.into_inner()).clone();
            if let Some(id) = query_param(&request.query, "id")
                .or_else(|| query_param(&request.query, "playlist_id"))
            {
                let playlist = playlists.iter().find(|playlist| playlist.id == id).cloned();
                if let Some(playlist) = playlist {
                    let tracks: Vec<RemoteLibraryEntry> = {
                        let library = handle.inner.library.lock().unwrap_or_else(|e| e.into_inner());
                        playlist
                            .track_ids
                            .iter()
                            .filter_map(|track_id| {
                                library.iter().find(|entry| &entry.id == track_id).cloned()
                            })
                            .collect()
                    };
                    write_json(
                        &mut stream,
                        200,
                        json!({"playlist": playlist, "tracks": tracks}),
                    )
                    .await;
                } else {
                    write_json(&mut stream, 404, json!({"error": "playlist not found"})).await;
                }
            } else {
                write_json(&mut stream, 200, json!({"playlists": playlists})).await;
            }
        }
        ("GET", "/api/queue") => {
            let entries = handle.inner.queue.lock().unwrap_or_else(|e| e.into_inner()).clone();
            write_json(&mut stream, 200, json!({"entries": entries})).await;
        }
        ("GET", "/api/play-local-check") => {
            let track_id = query_param(&request.query, "track_id").unwrap_or_default();
            let hash = query_param(&request.query, "hash").unwrap_or_default();
            let mode = query_param(&request.query, "mode").unwrap_or_else(|| "play".to_string());
            let library_hit = !track_id.is_empty()
                && handle
                    .inner
                    .library
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .iter()
                    .any(|entry| entry.id == track_id);
            if library_hit {
                write_json(
                    &mut stream,
                    200,
                    json!(LocalUploadCheck {
                        exists: true,
                        library: true,
                        cached: false,
                    }),
                )
                .await;
            } else {
                let cached_hit = if hash.is_empty() {
                    None
                } else {
                    let cache = handle.inner.stream_cache.lock().unwrap_or_else(|e| e.into_inner());
                    cache.get(&hash).filter(|cached| cached.path.is_file()).cloned()
                };
                if let Some(cached) = cached_hit {
                    let command = cached_local_command(&cached, &mode);
                    handle
                        .inner
                        .commands
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .push_back(command);
                    write_json(
                        &mut stream,
                        200,
                        json!(LocalUploadCheck {
                            exists: true,
                            library: false,
                            cached: true,
                        }),
                    )
                    .await;
                } else {
                    write_json(
                        &mut stream,
                        200,
                        json!(LocalUploadCheck {
                            exists: false,
                            library: false,
                            cached: false,
                        }),
                    )
                    .await;
                }
            }
        }
        ("POST", "/api/control") => {
            let parsed: RemoteControlRequest = match serde_json::from_slice(&request.body) {
                Ok(parsed) => parsed,
                Err(_) => {
                    write_json(&mut stream, 400, json!({"ok": false, "error": "invalid json"})).await;
                    return Ok(());
                }
            };
            if parsed.command == "play_local_cached" {
                let hash = parsed
                    .value
                    .as_ref()
                    .and_then(|value| value.get("hash"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let mode = parsed
                    .value
                    .as_ref()
                    .and_then(|value| value.get("mode"))
                    .and_then(Value::as_str)
                    .unwrap_or("play")
                    .to_string();
                let cached = handle
                    .inner
                    .stream_cache
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .get(&hash)
                    .filter(|cached| cached.path.is_file())
                    .cloned();
                if let Some(cached) = cached {
                    let command = cached_local_command(&cached, &mode);
                    handle
                        .inner
                        .commands
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .push_back(command);
                    write_json(&mut stream, 200, json!({"ok": true})).await;
                } else {
                    write_json(&mut stream, 404, json!({"ok": false, "error": "not cached"})).await;
                }
                return Ok(());
            }
            let command = match parse_control(&parsed) {
                Ok(command) => command,
                Err(error) => {
                    write_json(&mut stream, 400, json!({"ok": false, "error": error})).await;
                    return Ok(());
                }
            };
            handle
                .inner
                .commands
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push_back(command);
            write_json(&mut stream, 200, json!({"ok": true})).await;
        }
        (
            _,
            "/api/ping"
            | "/api/state"
            | "/api/artwork"
            | "/api/control"
            | "/api/library"
            | "/api/playlists"
            | "/api/queue"
            | "/api/play-local-check",
        ) => {
            write_json(&mut stream, 405, json!({"error": "method not allowed"})).await;
        }
        (_, "/api/play-local") => {
            write_json(&mut stream, 405, json!({"error": "method not allowed"})).await;
        }
        _ => {
            write_json(&mut stream, 404, json!({"error": "not found"})).await;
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
    let value_string = || {
        request
            .value
            .as_ref()
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| "missing string value".to_string())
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
        "play_track_id" => Ok(RemoteCommand::PlayTrackId(value_string()?)),
        "play_next_id" => Ok(RemoteCommand::PlayNextId(value_string()?)),
        "enqueue_id" => Ok(RemoteCommand::EnqueueId(value_string()?)),
        "play_playlist_id" => Ok(RemoteCommand::PlayPlaylistId(value_string()?)),
        "shuffle_playlist_id" | "play_playlist_shuffle" => {
            Ok(RemoteCommand::ShufflePlaylistId(value_string()?))
        }
        "play_playlist_track_id" => {
            let value = request
                .value
                .as_ref()
                .ok_or_else(|| "missing playlist track payload".to_string())?;
            let playlist_id = value
                .get("playlist_id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let entry_id = value
                .get("entry_id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            if playlist_id.trim().is_empty() {
                return Err("play_playlist_track_id requires playlist_id".to_string());
            }
            Ok(RemoteCommand::PlayPlaylistTrackId {
                playlist_id,
                entry_id,
                track_id: value
                    .get("track_id")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            })
        }
        "play_playlist_payload" => {
            let value = request
                .value
                .as_ref()
                .ok_or_else(|| "missing playlist payload".to_string())?;
            let playlist_id = value
                .get("playlist_id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            if playlist_id.trim().is_empty() {
                return Err("play_playlist_payload requires playlist_id".to_string());
            }
            let playlist_name = value
                .get("playlist_name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .chars()
                .take(160)
                .collect::<String>();
            let shuffle = value.get("shuffle").and_then(Value::as_bool).unwrap_or(false);
            let start_entry_id = value
                .get("start_entry_id")
                .and_then(Value::as_str)
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.chars().take(160).collect::<String>());
            let start_index = value
                .get("start_index")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize;
            let entries: Vec<RemotePlaylistEntryRef> = value
                .get("entries")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .take(250)
                        .filter_map(|item| {
                            let track_id = item
                                .get("track_id")
                                .and_then(Value::as_str)?
                                .chars()
                                .take(160)
                                .collect::<String>();
                            if track_id.trim().is_empty() {
                                return None;
                            }
                            Some(RemotePlaylistEntryRef {
                                track_id,
                                entry_id: item
                                    .get("entry_id")
                                    .and_then(Value::as_str)
                                    .unwrap_or("")
                                    .chars()
                                    .take(160)
                                    .collect(),
                                title: item
                                    .get("title")
                                    .and_then(Value::as_str)
                                    .unwrap_or("")
                                    .chars()
                                    .take(300)
                                    .collect(),
                                artist: item
                                    .get("artist")
                                    .and_then(Value::as_str)
                                    .unwrap_or("")
                                    .chars()
                                    .take(300)
                                    .collect(),
                                album: item
                                    .get("album")
                                    .and_then(Value::as_str)
                                    .map(|value| value.chars().take(300).collect()),
                                duration_ms: item
                                    .get("duration_ms")
                                    .and_then(Value::as_u64)
                                    .unwrap_or(0),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            Ok(RemoteCommand::PlayPlaylistPayload {
                playlist_id,
                playlist_name,
                shuffle,
                entries,
                start_entry_id,
                start_index,
            })
        }
        "remove_queue_index" => Ok(RemoteCommand::RemoveQueueIndex(
            value_f64()?.max(0.0) as usize,
        )),
        "clear_queue" => Ok(RemoteCommand::ClearQueue),
        "play_youtube" => {
            let value = request
                .value
                .as_ref()
                .ok_or_else(|| "missing youtube payload".to_string())?;
            let id = value
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            if id.trim().is_empty() {
                return Err("play_youtube requires id".to_string());
            }
            Ok(RemoteCommand::PlayYoutube {
                id,
                title: value
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or("YouTube track")
                    .to_string(),
                artist: value
                    .get("artist")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                duration_ms: value
                    .get("duration_ms")
                    .and_then(Value::as_u64)
                    .unwrap_or(0),
                thumbnail: value
                    .get("thumbnail")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
            })
        }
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

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemotePing {
    pub name: String,
    pub hostname: String,
    pub version: String,
}

pub async fn ping(address: &str) -> Result<RemotePing, String> {
    let base = normalize_base_url(address);
    let url = format!("{base}/api/ping");
    let response = client()?
        .get(&url)
        .send()
        .await
        .map_err(|error| {
            let message = describe_request_error(&error);
            log::warn!("LAN remote ping to {base} failed: {message}");
            message
        })?;
    if !response.status().is_success() {
        return Err(format!("PC returned HTTP {}", response.status()));
    }
    let value: Value = response.json().await.map_err(|error| error.to_string())?;
    if value.get("ok").and_then(Value::as_bool) == Some(true) {
        Ok(RemotePing {
            name: value
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("AuroraMP")
                .to_string(),
            hostname: value
                .get("hostname")
                .and_then(Value::as_str)
                .map(sanitize_hostname)
                .unwrap_or_default(),
            version: value
                .get("version")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        })
    } else {
        Err("Unexpected ping response from PC.".to_string())
    }
}

pub async fn fetch_state(address: &str) -> Result<RemoteSnapshot, String> {
    let base = normalize_base_url(address);
    let url = format!("{base}/api/state");
    let response = client()?
        .get(&url)
        .send()
        .await
        .map_err(|error| {
            let message = describe_request_error(&error);
            log::warn!("LAN remote state fetch from {base} failed: {message}");
            message
        })?;
    if !response.status().is_success() {
        return Err(format!("PC returned HTTP {}", response.status()));
    }
    response
        .json::<RemoteSnapshot>()
        .await
        .map_err(|error| format!("Invalid state from PC: {error}"))
}

pub async fn fetch_artwork(address: &str) -> Result<Vec<u8>, String> {
    let base = normalize_base_url(address);
    let url = format!("{base}/api/artwork");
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
    command: &str,
    value: Option<Value>,
) -> Result<(), String> {
    let base = normalize_base_url(address);
    let url = format!("{base}/api/control");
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
    if !response.status().is_success() {
        return Err(format!("PC returned HTTP {}", response.status()));
    }
    Ok(())
}

async fn get_json_value(address: &str, path_and_query: &str) -> Result<Value, String> {
    let base = normalize_base_url(address);
    let url = format!("{base}{path_and_query}");
    let response = client()?
        .get(&url)
        .send()
        .await
        .map_err(|error| describe_request_error(&error))?;
    if !response.status().is_success() {
        return Err(format!("PC returned HTTP {}", response.status()));
    }
    response
        .json::<Value>()
        .await
        .map_err(|error| format!("Invalid response from PC: {error}"))
}

pub async fn fetch_library(
    address: &str,
    query: &str,
) -> Result<Vec<RemoteLibraryEntry>, String> {
    let q = urlencoding::encode(query.trim());
    let value = get_json_value(address, &format!("/api/library?q={q}")).await?;
    serde_json::from_value(value.get("tracks").cloned().unwrap_or(json!([])))
        .map_err(|error| format!("Invalid library from PC: {error}"))
}

pub async fn fetch_playlists(
    address: &str,
) -> Result<Vec<RemotePlaylistEntry>, String> {
    let value = get_json_value(address, "/api/playlists").await?;
    serde_json::from_value(value.get("playlists").cloned().unwrap_or(json!([])))
        .map_err(|error| format!("Invalid playlists from PC: {error}"))
}

pub async fn fetch_playlist_tracks(
    address: &str,
    playlist_id: &str,
) -> Result<(RemotePlaylistEntry, Vec<RemoteLibraryEntry>), String> {
    let id = urlencoding::encode(playlist_id);
    let value = get_json_value(address, &format!("/api/playlists?id={id}")).await?;
    let playlist = serde_json::from_value(value.get("playlist").cloned().unwrap_or(Value::Null))
        .map_err(|error| format!("Invalid playlist from PC: {error}"))?;
    let tracks = serde_json::from_value(value.get("tracks").cloned().unwrap_or(json!([])))
        .map_err(|error| format!("Invalid playlist tracks from PC: {error}"))?;
    Ok((playlist, tracks))
}

pub async fn fetch_queue(address: &str) -> Result<Vec<RemoteQueueEntry>, String> {
    let value = get_json_value(address, "/api/queue").await?;
    serde_json::from_value(value.get("entries").cloned().unwrap_or(json!([])))
        .map_err(|error| format!("Invalid queue from PC: {error}"))
}

pub async fn check_local_upload(
    address: &str,
    track_id: &str,
    hash: &str,
    mode: &str,
) -> Result<LocalUploadCheck, String> {
    let path = format!(
        "/api/play-local-check?track_id={}&hash={}&mode={}",
        urlencoding::encode(track_id),
        urlencoding::encode(hash),
        urlencoding::encode(mode)
    );
    let value = get_json_value(address, &path).await?;
    serde_json::from_value(value).map_err(|error| format!("Invalid upload check: {error}"))
}

pub async fn hash_file_sha256(path: &Path) -> Result<String, String> {
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || {
        use sha2::{Digest, Sha256};
        let mut file = std::fs::File::open(&path).map_err(|error| error.to_string())?;
        let mut hasher = Sha256::new();
        let mut buffer = [0u8; 64 * 1024];
        loop {
            let read = std::io::Read::read(&mut file, &mut buffer).map_err(|error| error.to_string())?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
        }
        Ok::<String, String>(hex::encode(hasher.finalize()))
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Streams a phone-local audio file to the PC LAN server without loading the
/// whole file into memory. `progress` receives cumulative bytes uploaded.
pub async fn upload_local_file(
    address: &str,
    path: &Path,
    meta: &LocalUploadMeta,
    hash: &str,
    progress: Arc<AtomicU64>,
) -> Result<(), String> {
    use tokio::io::AsyncReadExt;
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("audio.mp3");
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
        .unwrap_or_default();
    let content_type = audio_content_type_for_ext(&ext);
    if sanitize_audio_extension(file_name, content_type).is_none() {
        return Err("Unsupported audio file type for PC transfer.".to_string());
    }
    let len = tokio::fs::metadata(path)
        .await
        .map_err(|error| format!("Could not read audio file: {error}"))?
        .len();
    if len == 0 {
        return Err("Audio file is empty.".to_string());
    }
    if len > MAX_LOCAL_UPLOAD_BYTES {
        return Err("Audio file exceeds the 100 MB PC transfer limit.".to_string());
    }
    let base = normalize_base_url(address);
    let url = format!(
        "{base}/api/play-local?track_id={}&hash={}&title={}&artist={}&album={}&duration_ms={}&mode={}&filename={}",
        urlencoding::encode(&meta.track_id),
        urlencoding::encode(hash),
        urlencoding::encode(&meta.title),
        urlencoding::encode(&meta.artist),
        urlencoding::encode(meta.album.as_deref().unwrap_or("")),
        meta.duration_ms,
        urlencoding::encode(&meta.mode),
        urlencoding::encode(file_name),
    );
    let file = tokio::fs::File::open(path)
        .await
        .map_err(|error| format!("Could not open audio file: {error}"))?;
    progress.store(0, Ordering::Relaxed);
    let progress_stream = Arc::clone(&progress);
    let stream = futures_util::stream::unfold(
        (file, vec![0u8; 64 * 1024]),
        move |(mut file, mut buffer)| {
            let progress = Arc::clone(&progress_stream);
            async move {
                match file.read(&mut buffer).await {
                    Ok(0) => None,
                    Ok(read) => {
                        progress.fetch_add(read as u64, Ordering::Relaxed);
                        let chunk = buffer[..read].to_vec();
                        Some((Ok::<Vec<u8>, std::io::Error>(chunk), (file, buffer)))
                    }
                    Err(error) => Some((Err(error), (file, buffer))),
                }
            }
        },
    );
    let upload_client = reqwest::Client::builder()
        .timeout(Duration::from_secs(180))
        .build()
        .map_err(|error| format!("Could not initialize HTTP client: {error}"))?;
    let response = upload_client
        .post(&url)
        .header(reqwest::header::CONTENT_TYPE, content_type)
        .header(reqwest::header::CONTENT_LENGTH, len)
        .body(reqwest::Body::wrap_stream(stream))
        .send()
        .await
        .map_err(|error| {
            let message = describe_request_error(&error);
            log::warn!("LAN remote local upload to {base} failed: {message}");
            message
        })?;
    if !response.status().is_success() {
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        return Err(format!("PC rejected upload (HTTP {status}): {text}"));
    }
    Ok(())
}

/// Deduplicates discovery replies by hostname/address+port and preserves a
/// stable deterministic ordering so Android cards never jump around.
pub fn dedupe_discovered_pcs(list: Vec<DiscoveredPc>) -> Vec<DiscoveredPc> {
    let mut seen: HashMap<(String, String, u16), DiscoveredPc> = HashMap::new();
    for mut pc in list {
        pc.hostname = sanitize_hostname(&pc.hostname);
        if pc.hostname == "AuroraMP" && pc.name.trim().is_empty() {
            pc.name = "AuroraMP".to_string();
        }
        let key = (
            pc.hostname.to_ascii_lowercase(),
            pc.address.to_ascii_lowercase(),
            pc.port,
        );
        seen.entry(key).or_insert(pc);
    }
    let mut out: Vec<DiscoveredPc> = seen.into_values().collect();
    out.sort_by(|a, b| {
        a.hostname
            .to_ascii_lowercase()
            .cmp(&b.hostname.to_ascii_lowercase())
            .then_with(|| a.address.cmp(&b.address))
            .then_with(|| a.port.cmp(&b.port))
    });
    out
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
                    found.push(pc);
                }
            }
            _ => break,
        }
    }
    dedupe_discovered_pcs(found)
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
    async fn loopback_server_pin_free_and_dispatches_commands() {
        let server = RemoteServerHandle::new();
        let status = server.start_for_test(ip("127.0.0.1")).expect("start server");
        assert!(status.enabled);
        assert!(!status.hostname.is_empty());
        let address = status.address.expect("address");
        let greeting = ping(&address).await.expect("ping without PIN");
        assert!(!greeting.hostname.is_empty());
        let snapshot = RemoteSnapshot {
            server_name: "AuroraMP".to_string(),
            version: "test".to_string(),
            hostname: status.hostname.clone(),
            playing: true,
            position_ms: 1234,
            duration_ms: 5000,
            volume: 0.7,
            ..Default::default()
        };
        server.set_snapshot(snapshot.clone());
        let remote = fetch_state(&address).await.expect("state");
        assert_eq!(remote.position_ms, 1234);
        assert!(remote.playing);
        assert_eq!(remote.hostname, status.hostname);
        send_command(&address, "pause", None).await.expect("pause");
        send_command(&address, "seek", Some(json!(42.5))).await.expect("seek");
        let commands = server.drain_commands();
        assert_eq!(commands, vec![RemoteCommand::Pause, RemoteCommand::Seek(42.5)]);
        server.stop();
        assert!(!server.status().enabled);
    }

    #[test]
    fn hostname_sanitization_and_discovery_json_are_bounded_and_stable() {
        assert_eq!(sanitize_hostname("m1nem-artix\n"), "m1nem-artix");
        assert_eq!(sanitize_hostname("  ..  "), "AuroraMP");
        assert_eq!(sanitize_hostname("bad host/name"), "badhostname");
        assert!(sanitize_hostname(&"a".repeat(200)).len() <= 63);
        assert!(!detect_hostname().is_empty());
        let pc = DiscoveredPc {
            name: "AuroraMP".to_string(),
            hostname: "m1nem-artix".to_string(),
            address: "192.168.18.47".to_string(),
            port: 47821,
        };
        let json = serde_json::to_value(&pc).expect("json");
        assert_eq!(json.get("hostname").and_then(|v| v.as_str()), Some("m1nem-artix"));
        let deduped = dedupe_discovered_pcs(vec![
            pc.clone(),
            pc.clone(),
            DiscoveredPc {
                name: "AuroraMP".to_string(),
                hostname: "alpha".to_string(),
                address: "192.168.18.20".to_string(),
                port: 47821,
            },
        ]);
        assert_eq!(deduped.len(), 2);
        assert_eq!(deduped[0].hostname, "alpha");
        assert_eq!(deduped[1].hostname, "m1nem-artix");
    }
    #[test]
    fn upload_validation_rejects_unsafe_types_and_sizes() {
        assert_eq!(sanitize_audio_extension("song.mp3", "audio/mpeg"), Some("mp3"));
        assert_eq!(
            sanitize_audio_extension("..\\..\\evil.mp3", "audio/mpeg"),
            Some("mp3")
        );
        assert_eq!(sanitize_audio_extension("song.exe", "audio/mpeg"), None);
        assert_eq!(sanitize_audio_extension("song.html", "text/html"), None);
        assert_eq!(sanitize_audio_extension("song.mp3", "text/html"), None);
        assert_eq!(sanitize_audio_extension("noext", "audio/mpeg"), None);
        let name = sanitized_cache_filename("../teeny", "../../etc/passwd", "mp3");
        assert!(!name.contains('/') && !name.contains('\\') && !name.contains(".."));
        assert!(name.ends_with(".mp3"));
        assert_eq!(MAX_LOCAL_UPLOAD_BYTES, 100 * 1024 * 1024);
        assert!((MAX_LOCAL_UPLOAD_BYTES as usize + 1) > MAX_BODY_BYTES);
    }

    #[test]
    fn remote_cache_cleanup_removes_expired_and_oldest_files() {
        let root = std::env::temp_dir().join(format!("aurora-cache-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let old = root.join("old.mp3");
        let keep = root.join("keep.mp3");
        let fresh_a = root.join("a.mp3");
        let fresh_b = root.join("b.mp3");
        for (path, len) in [(&old, 100u64), (&keep, 100), (&fresh_a, 100), (&fresh_b, 100)] {
            std::fs::write(path, vec![0u8; len as usize]).unwrap();
        }
        let now = SystemTime::now();
        // Make `old` older than max_age by touching mtime via filetime-free trick:
        // cleanup with a zero max_age expires everything except keep.
        let removed = cleanup_remote_cache(&root, now, Duration::ZERO, 1000, Some(keep.as_path()));
        assert!(removed >= 3);
        assert!(keep.exists());
        // Now verify byte-cap trimming while keeping the newest protected file.
        std::fs::write(&fresh_a, vec![0u8; 100]).unwrap();
        std::fs::write(&fresh_b, vec![0u8; 100]).unwrap();
        std::fs::write(&keep, vec![0u8; 150]).unwrap();
        let removed = cleanup_remote_cache(
            &root,
            SystemTime::now() + Duration::from_secs(1),
            Duration::from_secs(3600),
            50,
            Some(keep.as_path()),
        );
        assert_eq!(removed, 2);
        assert!(keep.exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn loopback_catalog_endpoints_and_secure_local_upload() {
        let server = RemoteServerHandle::new();
        let cache = std::env::temp_dir().join(format!("aurora-upload-test-{}", uuid::Uuid::new_v4()));
        server.set_cache_dir(cache.clone());
        server.set_catalog(
            vec![RemoteLibraryEntry {
                id: "yt-1".to_string(),
                title: "Blue Bird".to_string(),
                artist: "Artist".to_string(),
                album: None,
                duration_ms: 120_000,
            }],
            vec![RemotePlaylistEntry {
                id: "pl-1".to_string(),
                name: "Favorites".to_string(),
                track_ids: vec!["yt-1".to_string()],
            }],
            vec![RemoteQueueEntry {
                entry_id: "e1".to_string(),
                track_id: "yt-1".to_string(),
                title: "Blue Bird".to_string(),
                artist: "Artist".to_string(),
                duration_ms: 120_000,
            }],
        );
        let status = server.start_for_test(ip("127.0.0.1")).expect("start server");
        let address = status.address.expect("address");

        // PIN-free LAN endpoints work directly without any token.
        let all = fetch_library(&address, "").await.expect("library");
        assert_eq!(all.len(), 1);
        let filtered = fetch_library(&address, "blue").await.expect("filtered");
        assert_eq!(filtered[0].id, "yt-1");
        assert!(fetch_library(&address, "zzz").await.expect("empty").is_empty());
        let playlists = fetch_playlists(&address).await.expect("playlists");
        assert_eq!(playlists[0].name, "Favorites");
        let (pl, tracks) = fetch_playlist_tracks(&address, "pl-1").await.expect("pl tracks");
        assert_eq!(pl.id, "pl-1");
        assert_eq!(tracks[0].id, "yt-1");
        let queue = fetch_queue(&address).await.expect("queue");
        assert_eq!(queue[0].entry_id, "e1");

        // Library-match preflight avoids transferring bytes.
        let check = check_local_upload(&address, "yt-1", "hashA", "play").await.expect("check");
        assert!(check.exists && check.library && !check.cached);
        assert!(server.drain_commands().is_empty());

        // Stream a local file to the PC; command carries metadata + temp path.
        let src = std::env::temp_dir().join(format!("aurora-src-{}.mp3", uuid::Uuid::new_v4()));
        std::fs::write(&src, b"ID3-fake-audio-payload".repeat(64)).unwrap();
        let hash = hash_file_sha256(&src).await.expect("hash");
        let meta = LocalUploadMeta {
            track_id: "phone-local-1".to_string(),
            hash: hash.clone(),
            title: "Phone Song".to_string(),
            artist: "Phone Artist".to_string(),
            album: Some("Phone Album".to_string()),
            duration_ms: 42_000,
            mode: "play".to_string(),
        };
        let progress = Arc::new(AtomicU64::new(0));
        upload_local_file(&address, &src, &meta, &hash, Arc::clone(&progress))
            .await
            .expect("upload");
        assert_eq!(progress.load(Ordering::Relaxed), std::fs::metadata(&src).unwrap().len());
        let commands = server.drain_commands();
        assert_eq!(commands.len(), 1);
        let RemoteCommand::PlayLocal { path, title, artist, mode, .. } = &commands[0] else {
            panic!("expected PlayLocal, got {:?}", commands[0]);
        };
        assert_eq!(title, "Phone Song");
        assert_eq!(artist, "Phone Artist");
        assert_eq!(mode, "play");
        assert!(Path::new(path).is_file());
        assert!(Path::new(path).starts_with(&cache));

        // Second check finds cached hash and queues PlayLocal without upload.
        let cached = check_local_upload(&address, "phone-local-1", &hash, "play").await.expect("cached check");
        assert!(cached.exists && cached.cached);
        let commands = server.drain_commands();
        assert!(matches!(&commands[0], RemoteCommand::PlayLocal { path: p, .. } if p == path));

        // Path traversal filename is rejected before any file is created.
        let traversal = reqwest::Client::new()
            .post(format!(
                "{}/api/play-local?track_id=x&hash=y&filename=..%2F..%2Fevil.mp3",
                normalize_base_url(&address)
            ))
            .header("Content-Type", "audio/mpeg")
            .body("nope")
            .send()
            .await
            .expect("traversal request");
        assert_eq!(traversal.status(), reqwest::StatusCode::BAD_REQUEST);

        // Oversized Content-Length is rejected with 413 without reading a body.
        {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let mut stream = tokio::net::TcpStream::connect(&address).await.expect("connect raw");
            let request = format!(
                "POST /api/play-local?track_id=x&hash=y&filename=a.mp3 HTTP/1.1\r\nHost: localhost\r\nContent-Type: audio/mpeg\r\nContent-Length: {}\r\n\r\n",
                MAX_LOCAL_UPLOAD_BYTES + 1
            );
            stream.write_all(request.as_bytes()).await.unwrap();
            let mut response = Vec::new();
            let _ = tokio::time::timeout(Duration::from_secs(2), stream.read_to_end(&mut response)).await;
            let text = String::from_utf8_lossy(&response);
            assert!(text.starts_with("HTTP/1.1 413"), "unexpected response: {text}");
        }

        // Unsupported upload type is rejected by the endpoint.
        let bad = reqwest::Client::new()
            .post(format!("{}/api/play-local?track_id=x&hash=y&filename=evil.exe", normalize_base_url(&address)))
            .header("Content-Type", "application/octet-stream")
            .body("nope")
            .send()
            .await
            .expect("bad upload request");
        assert_eq!(bad.status(), reqwest::StatusCode::BAD_REQUEST);

        server.stop();
        let _ = std::fs::remove_file(&src);
        let _ = std::fs::remove_dir_all(&cache);
    }

}
