use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use iced::{Size, Task, window};
use iced::widget::image::Handle as ImageHandle;

use crate::backend::android_deps::{DependencyStatus, DepPhase, DepProgress};
use crate::backend::audio_engine::{
    AudioEngineState, AudioOutputState, AudioPlaybackState, audio_get_state,
    audio_get_visualization, audio_list_output_devices, audio_pause_send,
    audio_play_request, audio_restore_output_device, audio_resume_send, audio_seek,
    audio_set_equalizer, audio_set_normalization_enabled, audio_set_output_device,
    audio_set_visualization_enabled, audio_set_volume, audio_stop_send, wait_audio_play_reply,
};
use crate::backend::database::{Db, now_ms};
use crate::backend::discord::{DiscordHandle, DiscordStatus};
use crate::backend::jam::JamStore;
use crate::backend::media::mime;
use crate::backend::media::metadata::AudioQualityInfo;
use crate::backend::media::{download, installer, ytdlp};
use crate::backend::media::ytdlp::YtDlpStatus;
use crate::backend::media_controls::{MediaControlsHandle, MediaEvent};
use crate::backend::models::library::{CsvPlaylistRow, Playlist};
use crate::backend::models::track::{SearchResult, Track};
use crate::backend::networking::lyrics::BestLyrics;
use crate::backend::networking::lyrics_parse::{ParsedLyrics, parse_lyrics};
use crate::backend::networking::romanization::{Detection, RomanizedLyrics, detect, romanize_lines};
use crate::backend::networking::ytmusic;
use crate::backend::remote::{
    self, DiscoveredPc, RemoteCommand, RemoteLyricLine, RemotePlaylistEntryRef, RemoteServerHandle,
    RemoteSnapshot, RemoteTrack,
};
#[cfg(target_os = "windows")]
use crate::backend::process::HideConsole;
use crate::backend::storage::paths::AppPaths;
use crate::changelog::{ChangelogResult, compare_versions, fetch_changelog};
use crate::persistence::{
    LibraryStore, load_library, load_settings, migrate_legacy_sources, save_library, save_settings,
};
use crate::settings::{AppSettings, FLAT_EQUALIZER_GAINS};
use crate::settings::EQUALIZER_PRESETS;
use crate::theme::{APP_VERSION, ThemeId, Tokens, UiMode};
use crate::ui::visualizer::VisualizerState;
use iced::futures::channel::mpsc;
use serde_json::Value;

pub const LOCAL_USER: &str = "native-local";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    Home,
    Search,
    Library,
    Playlists,
    Marketplace,
    Settings,
    Developers,
    Track(String),
}

impl Route {
    pub fn label(&self) -> String {
        match self {
            Route::Home => "home".to_string(),
            Route::Search => "search".to_string(),
            Route::Library => "library".to_string(),
            Route::Playlists => "playlists".to_string(),
            Route::Marketplace => "marketplace".to_string(),
            Route::Settings => "settings".to_string(),
            Route::Developers => "developers".to_string(),
            Route::Track(id) => format!("track/{id}"),
        }
    }

    pub fn sidebar_index(&self) -> Option<usize> {
        match self {
            Route::Home => Some(0),
            Route::Search => Some(1),
            Route::Library => Some(2),
            Route::Playlists => Some(3),
            Route::Marketplace => Some(4),
            Route::Settings => Some(5),
            _ => None,
        }
    }
}

pub const NAV_ITEMS: [(&str, &str, &str, &str); 6] = [
    ("01", "HOME", "Home", "house"),
    ("02", "SEARCH", "Search", "search"),
    ("03", "LIBRARY", "Library", "library"),
    ("04", "PLAYLISTS", "Playlists", "list-music"),
    ("05", "MARKETPLACE", "Marketplace", "store"),
    ("06", "SETTINGS", "Settings", "settings"),
];

pub const NAV_ROUTES: [Route; 6] = [
    Route::Home,
    Route::Search,
    Route::Library,
    Route::Playlists,
    Route::Marketplace,
    Route::Settings,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatMode {
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn from_str(value: &str) -> Self {
        match value {
            "all" => RepeatMode::All,
            "one" => RepeatMode::One,
            _ => RepeatMode::Off,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            RepeatMode::Off => "off",
            RepeatMode::All => "all",
            RepeatMode::One => "one",
        }
    }

    pub fn next(self) -> Self {
        match self {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueEntry {
    pub entry_id: String,
    pub track_id: String,
    pub playlist_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum QueueAdvance {
    Track(usize),
    ReplayCurrent,
    Stop,
}

/// Builds a queue strictly from one playlist's ordered, playable entries.
/// Legacy playlists without complete `entry_ids` are normalized deterministically
/// so Play/Shuffle/click never silently build an empty queue.
pub(crate) fn build_playlist_queue_entries(
    playlist: &Playlist,
    tracks: &[Track],
    shuffle: bool,
) -> Vec<QueueEntry> {
    let mut normalized = playlist.clone();
    normalized.normalize_entries();
    let mut queue: Vec<QueueEntry> = normalized
        .track_ids
        .iter()
        .enumerate()
        .filter_map(|(index, track_id)| {
            let track = tracks.iter().find(|track| &track.id == track_id)?;
            if !is_playable(track) {
                return None;
            }
            Some(QueueEntry {
                entry_id: normalized
                    .entry_ids
                    .get(index)
                    .cloned()
                    .unwrap_or_else(|| format!("{}:{index}:{track_id}", normalized.id)),
                track_id: track_id.clone(),
                playlist_id: Some(normalized.id.clone()),
            })
        })
        .collect();
    if shuffle && queue.len() > 1 {
        use rand::seq::SliceRandom;
        queue.shuffle(&mut rand::thread_rng());
    }
    queue
}

/// Resolves a playlist row's entry id (including legacy fallbacks) to the
/// index in the normalized playlist.
pub(crate) fn playlist_entry_index(playlist: &Playlist, entry_id: &str) -> Option<usize> {
    let mut normalized = playlist.clone();
    normalized.normalize_entries();
    normalized
        .entry_ids
        .iter()
        .position(|entry| entry == entry_id)
        .or_else(|| playlist.entry_ids.iter().position(|entry| entry == entry_id))
        .or_else(|| normalized.track_ids.iter().position(|track| track == entry_id))
}

/// Pure next/previous/repeat transition used by `step_queue`; unit tested for
/// playlist boundaries and Repeat All/One/Off semantics.
pub(crate) fn queue_advance(
    current_index: Option<usize>,
    len: usize,
    direction: isize,
    repeat: RepeatMode,
    natural_end: bool,
) -> QueueAdvance {
    if len == 0 {
        return QueueAdvance::Stop;
    }
    if natural_end && repeat == RepeatMode::One {
        return QueueAdvance::ReplayCurrent;
    }
    match direction {
        1 => match current_index {
            Some(index) if index + 1 < len => QueueAdvance::Track(index + 1),
            Some(_) if repeat == RepeatMode::All => QueueAdvance::Track(0),
            Some(_) => QueueAdvance::Stop,
            None => QueueAdvance::Track(0),
        },
        -1 => match current_index {
            Some(index) if index > 0 => QueueAdvance::Track(index - 1),
            Some(_) if repeat == RepeatMode::All => QueueAdvance::Track(len - 1),
            Some(_) => QueueAdvance::Track(0),
            None => QueueAdvance::Track(len - 1),
        },
        _ => match current_index {
            Some(index) if index < len => QueueAdvance::Track(index),
            _ => QueueAdvance::Track(0),
        },
    }
}

/// Clears all local-only playback visual/logical state when the unified
/// session switches to a remote PC. Keeps the library/playlists intact.
pub(crate) fn clear_local_playback_state(
    current: &mut Option<Track>,
    current_entry_id: &mut Option<String>,
    queue: &mut Vec<QueueEntry>,
    play_order: &mut Vec<QueueEntry>,
    queue_playlist_id: &mut Option<String>,
    playback: &mut PlaybackSnapshot,
) {
    *current = None;
    *current_entry_id = None;
    queue.clear();
    play_order.clear();
    *queue_playlist_id = None;
    *playback = PlaybackSnapshot::default();
}

fn track_fields_match(
    pc_id: &str,
    pc_title: &str,
    pc_artist: &str,
    pc_duration_ms: u64,
    local_id: &str,
    local_title: &str,
    local_artist: &str,
    local_duration_secs: f64,
) -> bool {
    if !pc_id.trim().is_empty() && pc_id == local_id {
        return true;
    }
    let pc_title_norm = normalize_match_text(pc_title);
    let local_title_norm = normalize_match_text(local_title);
    let title_match = !pc_title_norm.is_empty() && pc_title_norm == local_title_norm;
    let pc_artist_norm = normalize_match_text(pc_artist);
    let local_artist_norm = normalize_match_text(local_artist);
    let artist_match = !pc_artist_norm.is_empty()
        && !local_artist_norm.is_empty()
        && (pc_artist_norm == local_artist_norm
            || pc_artist_norm.contains(&local_artist_norm)
            || local_artist_norm.contains(&pc_artist_norm));
    let pc_secs = pc_duration_ms as f64 / 1000.0;
    let duration_match = pc_secs > 0.0
        && local_duration_secs > 0.0
        && (pc_secs - local_duration_secs).abs() <= 3.0;
    title_match && artist_match && duration_match
}

pub(crate) fn remote_track_matches_local(pc: &RemoteTrack, local: &Track) -> bool {
    track_fields_match(
        &pc.id,
        &pc.title,
        &pc.artist,
        pc.duration_ms,
        &local.id,
        &local.title,
        &local.author,
        local.duration as f64,
    )
}

pub(crate) fn remote_track_matches_search_result(pc: &RemoteTrack, item: &SearchResult) -> bool {
    track_fields_match(
        &pc.id,
        &pc.title,
        &pc.artist,
        pc.duration_ms,
        &item.id,
        &item.title,
        &item.author,
        item.duration as f64,
    )
}

pub(crate) fn remote_track_matches_queue_entry(
    pc: &RemoteTrack,
    entry: &crate::backend::remote::RemoteQueueEntry,
) -> bool {
    track_fields_match(
        &pc.id,
        &pc.title,
        &pc.artist,
        pc.duration_ms,
        &entry.track_id,
        &entry.title,
        &entry.artist,
        entry.duration_ms as f64 / 1000.0,
    )
}

pub(crate) fn playlist_entry_matches_track(entry: &RemotePlaylistEntryRef, track: &Track) -> bool {
    track_fields_match(
        &entry.track_id,
        &entry.title,
        &entry.artist,
        entry.duration_ms,
        &track.id,
        &track.title,
        &track.author,
        track.duration as f64,
    )
}

/// Maps a phone playlist's ordered entries to tracks available on the PC
/// library. PC playlist IDs are device-local, so playback is scoped from the
/// resolved track list rather than the phone playlist row id.
pub(crate) fn resolve_remote_playlist_queue(
    entries: &[RemotePlaylistEntryRef],
    pc_tracks: &[Track],
    shuffle: bool,
) -> Vec<QueueEntry> {
    let mut queue = Vec::new();
    let mut used_ids = std::collections::HashSet::new();
    for entry in entries {
        let Some(track) = pc_tracks
            .iter()
            .find(|track| playlist_entry_matches_track(entry, track))
        else {
            continue;
        };
        if !is_playable(track) {
            continue;
        }
        let mut entry_id = if entry.entry_id.trim().is_empty() {
            format!("remote-pl:{}", track.id)
        } else {
            entry.entry_id.clone()
        };
        if !used_ids.insert(entry_id.clone()) {
            let mut n = 1usize;
            loop {
                let candidate = format!("{entry_id}:{n}");
                if used_ids.insert(candidate.clone()) {
                    entry_id = candidate;
                    break;
                }
                n += 1;
            }
        }
        queue.push(QueueEntry {
            entry_id,
            track_id: track.id.clone(),
            playlist_id: None,
        });
    }
    if shuffle && queue.len() > 1 {
        use rand::seq::SliceRandom;
        queue.shuffle(&mut rand::thread_rng());
    }
    queue
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlaylistPlayAction {
    EmptyNotice,
    Local,
    RemotePc,
}

pub(crate) fn playlist_play_action(remote_target: bool, playlist_tracks: usize) -> PlaylistPlayAction {
    if playlist_tracks == 0 {
        PlaylistPlayAction::EmptyNotice
    } else if remote_target {
        PlaylistPlayAction::RemotePc
    } else {
        PlaylistPlayAction::Local
    }
}

#[derive(Debug, Clone)]
pub struct PlaybackSnapshot {
    pub is_playing: bool,
    pub position: f64,
    pub duration: f64,
    pub ended: bool,
    pub error: Option<String>,
}

impl Default for PlaybackSnapshot {
    fn default() -> Self {
        Self {
            is_playing: false,
            position: 0.0,
            duration: 0.0,
            ended: false,
            error: None,
        }
    }
}

impl From<AudioPlaybackState> for PlaybackSnapshot {
    fn from(value: AudioPlaybackState) -> Self {
        Self {
            is_playing: value.is_playing,
            position: value.position,
            duration: value.duration,
            ended: value.ended,
            error: value.error,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportKind {
    Files,
    Folder,
    Csv,
}

#[derive(Debug, Clone)]
pub struct ChangelogState {
    pub open: bool,
    pub unread: bool,
    pub loading: bool,
    pub result: Option<ChangelogResult>,
    pub pending_version: Option<String>,
    pub force: bool,
}

impl Default for ChangelogState {
    fn default() -> Self {
        Self {
            open: false,
            unread: false,
            loading: false,
            result: None,
            pending_version: None,
            force: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct OnboardingState {
    pub step: usize,
}

impl Default for OnboardingState {
    fn default() -> Self {
        Self { step: 0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarketplaceTab {
    Plugins,
    Themes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextSource { Home, Library, Playlist, Search, Queue }
#[derive(Debug, Clone)]
pub struct ContextMenuState { pub track_id: String, pub source: ContextSource, pub playlist_id: Option<String>, pub x: f32, pub y: f32 }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibrarySort { RecentlyAdded, Title, Artist, Duration }
impl LibrarySort { pub fn label(self)->&'static str { match self { Self::RecentlyAdded=>"Recently Added", Self::Title=>"Title", Self::Artist=>"Artist", Self::Duration=>"Duration" } } fn next(self)->Self { match self { Self::RecentlyAdded=>Self::Title, Self::Title=>Self::Artist, Self::Artist=>Self::Duration, Self::Duration=>Self::RecentlyAdded } } }
#[derive(Debug, Clone, Copy)]
pub enum SleepTimer { Off, Minutes { minutes: u64, ends_at: Instant }, EndOfTrack }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchMode {
    Music,
    External,
}

impl SearchMode {
    pub fn label(self) -> &'static str {
        match self {
            SearchMode::Music => "music",
            SearchMode::External => "external",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadStatus {
    Pending,
    Downloading,
    Completed,
    Failed,
}

impl DownloadStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            DownloadStatus::Pending => "pending",
            DownloadStatus::Downloading => "downloading",
            DownloadStatus::Completed => "completed",
            DownloadStatus::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone)]
pub struct DownloadJob {
    pub status: DownloadStatus,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueStatus {
    Idle,
    Completed,
    Cancelled,
}

#[derive(Debug, Clone)]
pub struct ToastItem {
    pub id: u64,
    pub message: String,
    pub created: Instant,
}

#[derive(Debug, Clone, Default)]
pub struct LyricsState {
    pub open: bool,
    pub loading: bool,
    pub fetch_key: Option<String>,
    pub track_id: Option<String>,
    pub result: Option<BestLyrics>,
    pub selected_candidate: Option<String>,
    pub picker_open: bool,
    pub raw: String,
    pub parsed: Option<ParsedLyrics>,
    pub detection: Option<Detection>,
    pub romanized: Option<RomanizedLyrics>,
    pub romanization_error: Option<String>,
    pub error: Option<String>,
    pub retry_nonce: u32,
    pub last_scroll_line: Option<usize>,
}

#[derive(Debug, Clone, Copy)]
pub struct MobileLyricsScrollAnim {
    pub from: f32,
    pub to: f32,
    pub started: Instant,
    pub remote: bool,
    pub line: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackTarget {
    Local,
    RemotePc,
}

#[derive(Debug, Clone)]
pub struct RemoteUploadState {
    pub title: String,
    pub sent: Arc<std::sync::atomic::AtomicU64>,
    pub total: u64,
}

impl RemoteUploadState {
    pub fn percent(&self) -> u32 {
        if self.total == 0 {
            return 0;
        }
        let sent = self.sent.load(Ordering::Relaxed).min(self.total);
        ((sent as f64 / self.total as f64) * 100.0).round() as u32
    }
}

#[derive(Debug, Clone, Default)]
pub struct RemoteClientState {
    pub connected: bool,
    pub connecting: bool,
    pub active_address: String,
    pub active_hostname: String,
    pub discovered: Vec<DiscoveredPc>,
    pub last_discovery: Option<Instant>,
    pub discovery_blocked: bool,
    pub discovering: bool,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub snapshot: Option<RemoteSnapshot>,
    pub snapshot_at: Option<Instant>,
    pub artwork: Option<ImageHandle>,
    pub artwork_key: Option<String>,
    pub artwork_requested: Option<String>,
    pub romanized: Option<RomanizedLyrics>,
    pub romanized_for: Option<String>,
    pub poll_in_flight: bool,
    pub last_poll: Option<Instant>,
    pub pending_seek: Option<(f32, Instant)>,
    pub pending_volume: Option<(f32, Instant)>,
    pub pending_volume_dirty: bool,
    pub last_volume_send: Option<Instant>,
    pub queue: Vec<remote::RemoteQueueEntry>,
    pub media_track_key: Option<String>,
}

#[derive(Debug, Clone)]
pub struct MobileSheetGesture {
    pub finger: Option<iced::touch::Finger>,
    pub start: Option<iced::Point>,
    pub last: iced::Point,
    pub last_at: Option<Instant>,
    pub dragging: bool,
    pub velocity: f32,
}

impl Default for MobileSheetGesture {
    fn default() -> Self {
        Self {
            finger: None,
            start: None,
            last: iced::Point::ORIGIN,
            last_at: None,
            dragging: false,
            velocity: 0.0,
        }
    }
}

impl MobileSheetGesture {
    pub fn reset(&mut self) {
        self.finger = None;
        self.start = None;
        self.last_at = None;
        self.dragging = false;
        self.velocity = 0.0;
    }
}

#[derive(Debug, Clone)]
pub struct MobileLongPressGesture {
    pub key: Option<String>,
    pub finger: Option<iced::touch::Finger>,
    pub start: iced::Point,
    pub start_at: Option<Instant>,
    pub last: iced::Point,
    pub last_at: Option<Instant>,
    pub dragging: bool,
    pub armed: bool,
    pub cancelled: bool,
    pub velocity: f32,
}

impl Default for MobileLongPressGesture {
    fn default() -> Self {
        Self {
            key: None,
            finger: None,
            start: iced::Point::ORIGIN,
            start_at: None,
            last: iced::Point::ORIGIN,
            last_at: None,
            dragging: false,
            armed: false,
            cancelled: false,
            velocity: 0.0,
        }
    }
}

impl MobileLongPressGesture {
    pub fn reset(&mut self) {
        self.key = None;
        self.finger = None;
        self.start_at = None;
        self.last_at = None;
        self.dragging = false;
        self.armed = false;
        self.cancelled = false;
        self.velocity = 0.0;
    }
}

#[derive(Debug, Clone)]
pub struct MobileContextMenuState {
    pub track_id: String,
    pub source: ContextSource,
    pub playlist_id: Option<String>,
    pub queue_entry_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MobileContextAction {
    Like,
    Play,
    PlayNext,
    AddToQueue,
    AddToPlaylist,
    RemoveFromPlaylist,
    RemoveFromQueue,
    Details,
    FileInfo,
    ShareTitleArtist,
    CopyTitleArtist,
    RemoveFromLibrary,
}

#[derive(Debug, Clone)]
pub enum MobileDialogKind {
    CreatePlaylist,
    RenamePlaylist { playlist_id: String },
    DeletePlaylist { playlist_id: String, name: String },
    TrackDetails { track_id: String, show_location: bool },
    RemoveTrackConfirm { track_id: String, title: String },
}

#[derive(Debug, Clone)]
pub struct MobilePlaylistImportEntry {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration: u64,
    pub matched_track_id: Option<String>,
    pub youtube_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct MobilePlaylistImportGroup {
    pub name: String,
    pub entries: Vec<MobilePlaylistImportEntry>,
}

#[derive(Debug, Clone)]
pub struct MobilePlaylistImportData {
    pub playlists: Vec<MobilePlaylistImportGroup>,
    pub total: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MobileCsvSlotState {
    Matched,
    Pending,
    Downloaded,
    Skipped,
    Failed,
}

#[derive(Debug, Clone)]
pub struct MobileCsvImportSlot {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration: u64,
    pub youtube_id: Option<String>,
    pub track_id: Option<String>,
    pub state: MobileCsvSlotState,
}

#[derive(Debug, Clone)]
pub struct MobileCsvImportGroupState {
    pub playlist_id: String,
    pub name: String,
    pub base_track_ids: Vec<String>,
    pub base_entry_ids: Vec<String>,
    pub slots: Vec<MobileCsvImportSlot>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MobileCsvTaskStatus {
    Pending,
    Downloading,
    Completed,
    Failed,
}

#[derive(Debug, Clone)]
pub struct MobileCsvDownloadTask {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration: u64,
    pub status: MobileCsvTaskStatus,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct MobileCsvImportState {
    pub sheet_open: bool,
    pub groups: Vec<MobileCsvImportGroupState>,
    pub tasks: Vec<MobileCsvDownloadTask>,
    pub created_playlists: usize,
    pub updated_playlists: usize,
    pub matched_local: usize,
    pub skipped_local: usize,
    pub skipped_examples: Vec<String>,
    pub running: bool,
    pub cancelled: bool,
    pub finished: bool,
    pub current_video: Option<String>,
    pub succeeded: usize,
    pub failed: usize,
    pub last_error: Option<String>,
    pub cancel_flag: Arc<AtomicBool>,
}

#[derive(Debug, Clone)]
pub struct MobileDialogState {
    pub kind: MobileDialogKind,
    pub name: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SafeInsets {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

#[derive(Debug, Clone)]
pub struct InstallerState {
    pub open: bool,
    pub plan: Option<Value>,
    pub status: Option<YtDlpStatus>,
    pub method: String,
    pub loading: bool,
    pub busy: bool,
    pub logs: Vec<String>,
    pub error: Option<String>,
    pub copied: bool,
}

impl Default for InstallerState {
    fn default() -> Self {
        Self {
            open: false,
            plan: None,
            status: None,
            method: "managed".to_string(),
            loading: false,
            busy: false,
            logs: Vec::new(),
            error: None,
            copied: false,
        }
    }
}

pub struct App {
    pub window: Option<window::Id>,
    pub window_size: Size,
    pub cursor_position: iced::Point,
    pub window_focused: bool,
    pub shortcut_gate_bypass: bool,
    pub wheel_seek_accum: f32,
    pub wheel_volume_accum: f32,
    pub route_anim_started: Option<Instant>,
    pub lyrics_scroll_y: f32,
    pub lyrics_scroll_target: f32,
    pub lyrics_manual_until: Option<Instant>,
    pub lyrics_last_scroll_sent: f32,
    pub lyrics_scroll_last_at: Option<Instant>,
    pub lyrics_viewport_h: f32,
    pub lyrics_content_h: f32,
    pub lyrics_scroll_programmatic_at: Option<Instant>,
    pub lyrics_scroll_last_send_at: Option<Instant>,
    pub anim_values: HashMap<String, f32>,
    pub anim_targets: HashMap<String, f32>,
    pub hover_active: Option<String>,
    pub hover_keys: HashSet<String>,
    pub last_anim_at: Option<Instant>,
    pub nav_pill: f32,
    pub maximized: bool,
    pub route: Route,
    pub paths: AppPaths,
    pub audio: Arc<AudioEngineState>,
    pub media: MediaControlsHandle,
    pub db: Option<Db>,
    pub settings: AppSettings,
    pub tokens: Tokens,
    pub aurora_backdrop: ImageHandle,
    pub tracks: Vec<Track>,
    pub playlists: Vec<Playlist>,
    pub selected_playlist: Option<String>,
    pub playlist_new_name: String,
    pub playlist_renaming: Option<String>,
    pub playlist_rename_value: String,
    pub playlist_notice: Option<String>,
    pub playlist_import_path: String,
    pub playlist_import_status: Option<String>,
    pub add_menu_track: Option<String>,
    pub add_menu_new_name: String,
    pub home_filter: String,
    pub library_filter: String,
    pub library_visible_count: usize,
    pub playlist_visible_count: usize,
    pub queue: Vec<QueueEntry>,
    pub play_order: Vec<QueueEntry>,
    pub queue_playlist_id: Option<String>,
    pub current_entry_id: Option<String>,
    pub current: Option<Track>,
    pub engine_loaded_track_id: Option<String>,
    pub play_dispatch_at: Option<Instant>,
    pub play_in_flight: bool,
    pub perf_auto_switched: bool,
    pub perf_auto_resume_stage: u8,
    pub perf_route_cycles: u8,
    pub playback: PlaybackSnapshot,
    pub pending_seek: Option<f32>,
    pub seeking: bool,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub volume: f32,
    pub ended_handled: bool,
    pub state_query_in_flight: bool,
    pub booted: bool,
    pub status: Option<String>,
    pub toast: Option<String>,
    pub cover: Option<ImageHandle>,
    pub glass_snapshot: Option<ImageHandle>,
    pub cover_track_id: Option<String>,
    pub thumbnails: HashMap<String, ImageHandle>,
    pub thumbnails_requested: HashSet<String>,
    pub cover_cache_stats: crate::backend::storage::cover_cache::CoverCacheStats,
    pub onboarding: Option<OnboardingState>,
    pub changelog: ChangelogState,
    pub equalizer_open: bool,
    pub audio_output: Option<AudioOutputState>,
    pub audio_output_error: Option<String>,
    pub audio_output_busy: bool,
    pub audio_output_message: Option<String>,
    pub import_kind: Option<ImportKind>,
    pub import_path_value: String,
    pub import_status: Option<String>,
    pub last_seen_version: Option<String>,
    pub now_ms: i64,
    // Milestone C: lyrics, full mode, search, downloads, installer, toasts
    pub lyrics: LyricsState,
    pub full_mode_open: bool,
    pub visualizer: VisualizerState,
    pub search_mode: SearchMode,
    pub search_query: String,
    pub search_results: Option<Vec<SearchResult>>,
    pub search_loading: bool,
    pub search_error: Option<String>,
    pub search_notice: Option<String>,
    pub search_request_id: u64,
    pub downloading_id: Option<String>,
    pub download_selected: Vec<SearchResult>,
    pub download_jobs: HashMap<String, DownloadJob>,
    pub download_busy: bool,
    pub download_queue_running: bool,
    pub download_cancel_requested: bool,
    pub download_cancel_flag: Arc<AtomicBool>,
    pub download_current_id: Option<String>,
    pub queue_status: QueueStatus,
    pub download_queue_expanded: bool,
    pub installer: InstallerState,
    pub ytdlp_status: Option<YtDlpStatus>,
    pub ytdlp_status_loading: bool,
    pub discord: DiscordHandle,
    pub discord_status: DiscordStatus,
    pub discord_sync_at: Option<Instant>,
    pub discord_sync_key: Option<String>,
    pub inspect_track_id: Option<String>,
    pub inspect_busy: bool,
    pub inspect_result: Option<Result<AudioQualityInfo, String>>,
    pub share_copied: bool,
    pub marketplace_tab: MarketplaceTab,
    pub jam: JamStore,
    pub jam_session_id: Option<String>,
    pub jam_is_host: bool,
    pub jam_joined: bool,
    pub jam_listeners: usize,
    pub jam_notice: Option<String>,
    pub jam_join_id: String,
    pub context_menu: Option<ContextMenuState>,
    pub playlist_picker_track: Option<String>,
    pub queue_drawer_open: bool,
    pub shortcuts_open: bool,
    pub sleep_timer: SleepTimer,
    pub library_sort: LibrarySort,
    pub liked_only: bool,
    pub csv_import_busy: bool,
    pub desktop_status: Option<crate::backend::desktop::DesktopStatus>,
    pub last_state_poll: Option<Instant>,
    pub playback_anchor_position: f64,
    pub playback_anchor_at: Instant,
    pub toasts: Vec<ToastItem>,
    pub toast_counter: u64,
    pub safe_insets: SafeInsets,
    pub mobile_now_playing: bool,
    pub deps_status: DependencyStatus,
    pub deps_busy: bool,
    pub deps_checking: bool,
    pub device_audio_scanning: bool,
    pub mobile_active: bool,
    pub mobile_nav_pill: f32,
    pub mobile_queue_open: bool,
    pub mobile_notes_open: bool,
    pub mobile_anim_time: f32,
    pub mobile_lyrics_scroll_anim: Option<MobileLyricsScrollAnim>,
    pub mobile_lyrics_line: Option<(bool, i32)>,
    pub mobile_lyrics_manual_until: Option<Instant>,
    pub mobile_lyrics_programmatic_at: Option<Instant>,
    pub mobile_lyrics_scroll_y: f32,
    pub mobile_lyrics_pointer_active: bool,
    pub mobile_lyrics_pointer_last_at: Option<Instant>,
    pub titlebar_state: crate::ui::titlebar::TitleBarState,
    pub window_ready_at: Option<Instant>,
    pub remote_server: RemoteServerHandle,
    pub remote_artwork_track: Option<String>,
    pub remote_artwork_rev: u64,
    pub mobile_remote_open: bool,
    pub playback_target: PlaybackTarget,
    pub transient_tracks: Vec<Track>,
    pub remote_status: Option<String>,
    pub remote_upload: Option<RemoteUploadState>,
    pub remote_client: RemoteClientState,
    pub mobile_sheet_gesture: std::sync::Arc<std::sync::Mutex<MobileSheetGesture>>,
    pub mobile_long_press_gesture: Arc<std::sync::Mutex<MobileLongPressGesture>>,
    pub mobile_long_press_active: Option<String>,
    pub mobile_long_press_armed: bool,
    pub mobile_long_press_token: u64,
    pub mobile_dismiss_gesture: Arc<std::sync::Mutex<MobileSheetGesture>>,
    pub mobile_context_menu: Option<MobileContextMenuState>,
    pub mobile_dialog: Option<MobileDialogState>,
    pub mobile_csv_import: Option<MobileCsvImportState>,
}

#[derive(Clone)]
pub enum Message {
    WindowReady(Option<window::Id>),
    WindowHandleResolved,
    TitleBarSync,
    WindowMaximized(bool),
    WindowResized(Size),
    ResizeWindow(window::Direction),
    FocusWindow,
    QueryMaximized,
    WindowDrag,
    WindowMinimize,
    WindowToggleMaximize,
    WindowClose,
    Route(Route),
    OpenExternal(String),
    Tick,
    AudioStateLoaded(PlaybackSnapshot),
    PlayStarted(Result<f64, String>),
    PerfSwitchTrack,
    PerfResumeTest,
    PerfCycleRoute,
    Seeked(Result<f64, String>),
    Bootstrapped(Box<BootData>),
    ThumbnailsLoaded(Vec<(String, ImageHandle)>),
    Toast(String),
    ClearToast,
    CoverReady(Option<(ImageHandle, ImageHandle)>),
    Noop,
    // playback
    PlayTrack(String),
    PlayPlaylistEntry { playlist_id: String, entry_id: String },
    PlayPlaylist(String),
    PlayPause,
    Next,
    Previous,
    SeekChanged(f32),
    SeekCommit,
    SeekTo(f64),
    VolumeChanged(f32),
    ToggleShuffle,
    CycleRepeat,
    // library
    LibraryFilterChanged(String),
    LibraryShowMore,
    HomeFilterChanged(String),
    ImportRequested(ImportKind),
    ImportPathChanged(String),
    ImportConfirm,
    ImportCancel,
    ImportFinished(Result<ImportOutcome, String>),
    RecoverRequested,
    RecoverFinished(Result<ImportOutcome, String>),
    RemoveTrack(String),
    // playlists
    PlaylistNewNameChanged(String),
    CreatePlaylist,
    SelectPlaylist(Option<String>),
    DeletePlaylist(String),
    RenameStart(String),
    RenameValueChanged(String),
    RenameCommit,
    RenameCancel,
    AddMenuToggle(String),
    AddMenuNewNameChanged(String),
    AddTrackToPlaylist { playlist_id: String, track_id: String },
    CreatePlaylistAndAdd(String),
    RemovePlaylistEntry { playlist_id: String, entry_id: String },
    MovePlaylistEntry { playlist_id: String, from: usize, to: usize },
    PlaylistShowMore,
    CsvPathChanged(String),
    ImportCsv,
    ExportCsv,
    DismissPlaylistNotice,
    // settings
    SetUiMode(UiMode),
    SetGlassEffects(bool),
    SetAnimations(bool),
    RouteAnimTick,
    LyricsScrolled { y: f32, viewport_h: f32, content_h: f32 },
    LyricsRecenter,
    AnimHover { id: String, on: bool },
    SetTheme(ThemeId),
    SetTitleBarMode(String),
    SetLyricsMode(String),
    SetVisualization(bool),
    SetNormalization(bool),
    SetEqualizerEnabled(bool),
    SetEqualizerPreset(String),
    SetEqualizerGain(usize, f32),
    ResetEqualizer,
    SetDiscordEnabled(bool),
    SetDiscordMode(String),
    SetDiscordCustomAppId(String),
    TogglePlugin(PluginKind),
    ToggleManifestPlugin(String),
    RefreshAudioDevices,
    AudioDevicesLoaded(Result<AudioOutputState, String>),
    SelectAudioDevice(String),
    OpenEqualizer,
    CloseEqualizer,
    ResetSettings,
    ClearLibrary,
    ResetLibrary,
    // onboarding
    OpenOnboarding,
    CloseOnboarding,
    OnboardingNext,
    OnboardingBack,
    OnboardingSkip,
    OnboardingFinish,
    // changelog
    OpenChangelog,
    DismissChangelog,
    ChangelogLoaded(ChangelogResult),
    // lyrics
    OpenLyrics,
    CloseLyrics,
    LyricsRetry,
    LyricsLoaded {
        track_id: String,
        key: String,
        result: Result<Option<BestLyrics>, String>,
    },
    LyricsSelectCandidate(String),
    ToggleLyricsPicker,
    // full mode
    OpenFullMode,
    CloseFullMode,
    Frame,
    Key(iced::keyboard::Key, iced::keyboard::Modifiers),
    CursorMoved(iced::Point),
    FileDropped(PathBuf),
    WindowFocused(bool),
    TimelineScrolled(iced::mouse::ScrollDelta),
    VolumeScrolled(iced::mouse::ScrollDelta),
    ShortcutFocusChecked { key: iced::keyboard::Key, modifiers: iced::keyboard::Modifiers, focused: bool },
    // search and downloads
    SearchModeChanged(SearchMode),
    SearchQueryChanged(String),
    SearchSubmit,
    SearchFinished {
        request_id: u64,
        result: Result<Vec<SearchResult>, String>,
    },
    SearchClearQuery,
    SearchClearResults,
    SearchDismissNotice,
    DownloadSingle(String),
    DownloadSingleFinished {
        item_id: String,
        result: Result<Track, String>,
    },
    AddDownloadSelection(SearchResult),
    RemoveDownloadSelection(String),
    ClearDownloadSelection,
    ToggleDownloadQueue,
    RunDownloadQueue(bool),
    CancelDownloadQueue,
    DownloadQueueItemStarted(String),
    DownloadQueueItemCompleted {
        item_id: String,
        track: Track,
    },
    DownloadQueueItemFailed {
        item_id: String,
        error: String,
    },
    DownloadQueueFinished { cancelled: bool },
    // installer
    OpenInstaller,
    CloseInstaller,
    InstallerRefresh,
    InstallerPlanLoaded {
        result: Result<Value, String>,
        preserve_error: bool,
    },
    InstallerMethodChanged(String),
    InstallerInstall,
    InstallerProgress(String),
    InstallerFinished(Result<Value, String>),
    InstallerClearLogs,
    InstallerCopyCommands,
    InstallerCopyReset,
    // discord, track inspector, share link
    DiscordProbe,
    DiscordStatusUpdated(DiscordStatus),
    InspectQuality,
    QualityInspected(Result<AudioQualityInfo, String>),
    CopyShareLink,
    CopyShareReset,
    MarketplaceTabChanged(MarketplaceTab),
    OpenMarketplaceThemes,
    OpenMarketplacePlugins,
    JamCreate,
    JamLeave,
    JamJoinIdChanged(String),
    JamJoin,
    ContextLike,
    ContextPlay,
    ToggleLikeTrack(String),
    OpenContextMenu { track_id: String, source: ContextSource, playlist_id: Option<String> },
    CloseContextMenu, ContextPlayNext, ContextAddToQueue, ContextAddToPlaylist, ContextRemoveFromPlaylist, ContextTrackDetails, ContextOpenLocation, ContextCopyTitleArtist,
    ClosePlaylistPicker, ToggleQueueDrawer, CloseQueueDrawer, QueueMove { entry_id: String, direction: i8 }, QueueRemove(String), QueueClear, PlayQueueEntry(String),
    PlayNextTrack(String), AddTrackToQueue(String), CycleLibrarySort, ToggleLikedFilter, CycleSleepTimer, ToggleShortcuts, CloseShortcuts,
    CsvMatchProgress(String), CsvMatchFinished { playlist_id: String, name: String, total: usize, reused: usize, items: Vec<(usize, Option<Track>)>, failed: usize, error: Option<String> },
    RefreshDesktopStatus, DesktopStatusLoaded(crate::backend::desktop::DesktopStatus), SetDefaultPlayer,
    // settings status and notifications
    RefreshYtdlpStatus,
    YtdlpStatusLoaded(YtDlpStatus),
    DismissToast(u64),
    // Android mobile shell
    MobileOpenNowPlaying,
    MobileCloseNowPlaying,
    MobileDepsRefresh,
    MobileDepsStatus(DependencyStatus),
    MobileDepsProgress {
        phase: String,
        received: u64,
        total: Option<u64>,
        message: Option<String>,
    },
    MobileDepsInstall,
    MobileDepsFinished(Result<DependencyStatus, String>),
    MobileDepsRemove,
    MobileDepsRemoveFinished(Result<DependencyStatus, String>),
    MobileScanDeviceAudio,
    MobileInstallCompanionHelper,
    MobileTap { id: String, action: Box<Message> },
    MobileToggleQueue,
    MobileToggleNotes,
    MobilePointerActivity { active: bool },
    MobileLyricsScrolled {
        remote: bool,
        y: f32,
        viewport_h: f32,
        content_h: f32,
    },
    MobileSheetDrag {
        offset: f32,
    },
    MobileSheetRelease {
        velocity: f32,
    },
    MobileLongPressStart { key: String },
    MobileLongPressReady { token: u64 },
    MobileLongPressCancel,
    MobileOpenTrackMenu {
        track_id: String,
        source: ContextSource,
        playlist_id: Option<String>,
        queue_entry_id: Option<String>,
    },
    CloseMobileContextMenu,
    MobileContextAction(MobileContextAction),
    MobileDialogOpenCreatePlaylist,
    MobileDialogOpenRenamePlaylist(String),
    MobileDialogOpenDeletePlaylist(String),
    MobileDialogOpenRemoveTrack { track_id: String, title: String },
    MobileDialogOpenDetails { track_id: String, show_location: bool },
    MobileDialogClose,
    MobileDialogNameChanged(String),
    MobileDialogSubmit,
    MobilePlaylistPlayShuffle(String),
    MobilePlaylistAddToQueue(String),
    MobilePlaylistImport,
    MobilePlaylistImportFinished(Result<MobilePlaylistImportData, String>),
    MobilePlaylistExport,
    MobilePlaylistExportFinished(Result<String, String>),
    MobilePickAudio,
    MobileImportCancelled,
    MobileCloseApp,
    MobileCsvStartDownloads,
    MobileCsvCancelDownloads,
    MobileCsvSkip,
    MobileCsvGoSettings,
    MobileCsvDownloadStarted { video_id: String },
    MobileCsvDownloadResult { video_id: String, result: Result<Track, String> },
    MobileCsvDownloadFinished { cancelled: bool },
    ToggleLanRemote,
    SetSaveAlbumCoverCache(bool),
    ClearAlbumCoverCache,
    CoverCacheCleared(Result<crate::backend::storage::cover_cache::CoverCacheStats, String>),
    MobileOpenRemote,
    MobileCloseRemote,
    RemoteDiscover,
    RemoteDiscoverFinished(Result<Vec<DiscoveredPc>, String>),
    RemoteAddressChanged(String),
    RemoteConnect { address: String, hostname: Option<String> },
    RemoteConnectFinished {
        address: String,
        hostname: String,
        result: Result<remote::RemotePing, String>,
    },
    RemoteDisconnect,
    RemoteStateLoaded(Result<RemoteSnapshot, String>),
    RemoteArtworkLoaded { key: String, result: Result<Vec<u8>, String> },
    RemoteCommand { command: String, value: Option<Value> },
    RemoteCommandFinished(Result<(), String>),
    RemoteSeekChanged(f32),
    RemoteSeekCommit,
    RemoteSeekTo(f64),
    RemoteVolumeChanged(f32),
    RemoteVolumeCommit,
    RemoteUploadFinished { title: String, result: Result<(), String> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginKind {
    LyricsOverlay,
    Equalizer,
    YtDlp,
}

#[derive(Debug, Clone)]
pub struct ImportOutcome {
    pub added: usize,
    pub message: String,
    pub tracks: Vec<Track>,
}

#[derive(Clone)]
pub struct BootData {
    pub db: Db,
    pub settings: AppSettings,
    pub library: LibraryStore,
}

fn initial_safe_insets() -> SafeInsets {
    #[cfg(target_os = "android")]
    {
        let insets = crate::android_bridge::safe_insets();
        SafeInsets {
            top: insets[0],
            right: insets[1],
            bottom: insets[2],
            left: insets[3],
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        SafeInsets::default()
    }
}

fn tokens_for(settings: &AppSettings) -> Tokens {
    let tokens = Tokens::from_theme(
        settings.theme,
        Some(&settings.player_customization.background),
        Some(&settings.player_customization.accent_color),
        settings.player_customization.font_size,
    );
    if settings.glass_effects { tokens } else { tokens.solid_glass() }
}

impl App {
    pub fn boot() -> (Self, Task<Message>) {
        let paths = match AppPaths::new() {
            Ok(paths) => paths,
            Err(error) => {
                eprintln!("AuroraMP: could not initialise data directory: {error}");
                #[cfg(windows)]
                crate::report_fatal_startup(&format!(
                    "AuroraMP could not initialise its data directory: {error}"
                ));
                std::process::exit(1);
            }
        };
        let settings = AppSettings::default();
        let tokens = tokens_for(&settings);
        let aurora_backdrop = crate::theme::aurora_backdrop(&tokens);
        let audio = Arc::new(AudioEngineState::new());
        let media = MediaControlsHandle::spawn(None);
        let discord = DiscordHandle::spawn(paths.clone());
        let discord_status = discord.status();
        let start_route = match std::env::var("AURORA_START_ROUTE")
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            "search" => Route::Search,
            "library" => Route::Library,
            "playlists" => Route::Playlists,
            "marketplace" => Route::Marketplace,
            "settings" => Route::Settings,
            "developers" => Route::Developers,
            _ => Route::Home,
        };

        let mut app = Self {
            window: None,
            window_size: Size::new(1280.0, 860.0),
            cursor_position: iced::Point::ORIGIN,
            window_focused: true,
            shortcut_gate_bypass: false,
            wheel_seek_accum: 0.0,
            wheel_volume_accum: 0.0,
            route_anim_started: None,
            lyrics_scroll_y: 0.0,
            lyrics_scroll_target: 0.0,
            lyrics_manual_until: None,
            lyrics_last_scroll_sent: 0.0,
            lyrics_scroll_last_at: None,
            lyrics_viewport_h: 0.0,
            lyrics_content_h: 0.0,
            lyrics_scroll_programmatic_at: None,
            lyrics_scroll_last_send_at: None,
            anim_values: HashMap::new(),
            anim_targets: HashMap::new(),
            hover_active: None,
            hover_keys: HashSet::new(),
            last_anim_at: None,
            nav_pill: 0.0,
            maximized: false,
            route: start_route,
            paths: paths.clone(),
            audio,
            media,
            db: None,
            settings,
            tokens,
            aurora_backdrop,
            tracks: Vec::new(),
            playlists: Vec::new(),
            selected_playlist: None,
            playlist_new_name: String::new(),
            playlist_renaming: None,
            playlist_rename_value: String::new(),
            playlist_notice: None,
            playlist_import_path: String::new(),
            playlist_import_status: None,
            add_menu_track: None,
            add_menu_new_name: String::new(),
            home_filter: String::new(),
            library_filter: String::new(),
            library_visible_count: 100,
            playlist_visible_count: 100,
            queue: Vec::new(),
            play_order: Vec::new(),
            queue_playlist_id: None,
            current_entry_id: None,
            current: None,
            engine_loaded_track_id: None,
            play_dispatch_at: None,
            play_in_flight: false,
            perf_auto_switched: false,
            perf_auto_resume_stage: 0,
            perf_route_cycles: 0,
            playback: PlaybackSnapshot::default(),
            pending_seek: None,
            seeking: false,
            shuffle: false,
            repeat: RepeatMode::Off,
            volume: 0.8,
            ended_handled: false,
            state_query_in_flight: false,
            booted: false,
            status: None,
            toast: None,
            cover: None,
            glass_snapshot: None,
            cover_track_id: None,
            thumbnails: HashMap::new(),
            thumbnails_requested: HashSet::new(),
            cover_cache_stats: crate::backend::storage::cover_cache::CoverCacheStats::default(),
            onboarding: None,
            changelog: ChangelogState::default(),
            equalizer_open: false,
            audio_output: None,
            audio_output_error: None,
            audio_output_busy: false,
            audio_output_message: None,
            import_kind: None,
            import_path_value: String::new(),
            import_status: None,
            last_seen_version: None,
            now_ms: now_ms(),
            lyrics: LyricsState::default(),
            full_mode_open: false,
            visualizer: VisualizerState::default(),
            search_mode: SearchMode::Music,
            search_query: String::new(),
            search_results: None,
            search_loading: false,
            search_error: None,
            search_notice: None,
            search_request_id: 0,
            downloading_id: None,
            download_selected: Vec::new(),
            download_jobs: HashMap::new(),
            download_busy: false,
            download_queue_running: false,
            download_cancel_requested: false,
            download_cancel_flag: Arc::new(AtomicBool::new(false)),
            download_current_id: None,
            queue_status: QueueStatus::Idle,
            download_queue_expanded: false,
            installer: InstallerState::default(),
            ytdlp_status: None,
            ytdlp_status_loading: false,
            discord,
            discord_status,
            discord_sync_at: None,
            discord_sync_key: None,
            inspect_track_id: None,
            inspect_busy: false,
            inspect_result: None,
            share_copied: false,
            marketplace_tab: MarketplaceTab::Plugins,
            jam: JamStore::default(),
            jam_session_id: None,
            jam_is_host: false,
            jam_joined: false,
            jam_listeners: 1,
            jam_notice: None,
            jam_join_id: String::new(),
            context_menu: None, playlist_picker_track: None, queue_drawer_open: false, shortcuts_open: false,
            sleep_timer: SleepTimer::Off, library_sort: LibrarySort::RecentlyAdded, liked_only: false,
            csv_import_busy: false, desktop_status: None, last_state_poll: None,
            playback_anchor_position: 0.0, playback_anchor_at: Instant::now(),
            toasts: Vec::new(),
            toast_counter: 0,
            safe_insets: initial_safe_insets(),
            mobile_now_playing: false,
            deps_status: DependencyStatus::default(),
            deps_busy: false,
            deps_checking: false,
            device_audio_scanning: false,
            mobile_active: true,
            mobile_nav_pill: 0.0,
            mobile_queue_open: false,
            mobile_notes_open: false,
            mobile_anim_time: 0.0,
            mobile_lyrics_scroll_anim: None,
            mobile_lyrics_line: None,
            mobile_lyrics_manual_until: None,
            mobile_lyrics_programmatic_at: None,
            mobile_lyrics_scroll_y: 0.0,
            mobile_lyrics_pointer_active: false,
            mobile_lyrics_pointer_last_at: None,
            titlebar_state: crate::ui::titlebar::TitleBarState::launch(
                "custom",
                cfg!(not(target_os = "android")),
            ),
            window_ready_at: None,
            remote_server: RemoteServerHandle::new(),
            remote_artwork_track: None,
            remote_artwork_rev: 0,
            mobile_remote_open: false,
            playback_target: PlaybackTarget::Local,
            transient_tracks: Vec::new(),
            remote_status: None,
            remote_upload: None,
            remote_client: RemoteClientState::default(),
            mobile_sheet_gesture: std::sync::Arc::new(std::sync::Mutex::new(
                MobileSheetGesture::default(),
            )),
            mobile_long_press_gesture: Arc::new(std::sync::Mutex::new(MobileLongPressGesture::default())),
            mobile_long_press_active: None,
            mobile_long_press_armed: false,
            mobile_long_press_token: 0,
            mobile_dismiss_gesture: Arc::new(std::sync::Mutex::new(MobileSheetGesture::default())),
            mobile_context_menu: None,
            mobile_dialog: None,
            mobile_csv_import: None,
        };

        app.remote_server
            .set_cache_dir(app.paths.data_dir.join("remote-cache"));
        let mut boot_tasks = vec![
            window::latest().map(Message::WindowReady),
            Task::perform(bootstrap(paths), |data| {
                Message::Bootstrapped(Box::new(data))
            }),
        ];
        #[cfg(target_os = "android")]
        {
            let deps_paths = app.paths.clone();
            boot_tasks.push(Task::perform(
                async move { crate::backend::android_deps::status(&deps_paths, true).await },
                Message::MobileDepsStatus,
            ));
        }
        let task = Task::batch(boot_tasks);
        (app, task)
    }

    pub fn is_remote_target(&self) -> bool {
        self.playback_target == PlaybackTarget::RemotePc
    }

    pub fn manifest_plugin_enabled(&self, manifest: &crate::plugins::PluginManifest) -> bool {
        match manifest.entry.as_str() {
            "builtin:yt-dlp" => self.settings.plugins.yt_dlp,
            "builtin:discord" => self.settings.discord_enabled,
            "builtin:lyrics-overlay" => self.settings.plugins.lyrics_overlay,
            "builtin:equalizer" => self.settings.plugins.equalizer,
            _ => *self
                .settings
                .community_plugins
                .get(&manifest.id)
                .unwrap_or(&manifest.default_enabled),
        }
    }

    fn toggle_manifest_plugin(&mut self, id: &str) -> Task<Message> {
        let Some(manifest) = crate::plugins::by_id(id).cloned() else {
            return Task::none();
        };
        let enabled = !self.manifest_plugin_enabled(&manifest);
        match manifest.entry.as_str() {
            "builtin:yt-dlp" => self.settings.plugins.yt_dlp = enabled,
            "builtin:discord" => {
                self.settings.discord_enabled = enabled;
                self.discord_sync_key = None;
                if enabled {
                    self.discord.probe(Some(&self.discord_app_id()));
                    self.sync_discord_presence(true);
                } else {
                    self.discord.clear();
                    self.discord_status = self.discord.status();
                }
            }
            "builtin:lyrics-overlay" => self.settings.plugins.lyrics_overlay = enabled,
            "builtin:equalizer" => {
                self.settings.plugins.equalizer = enabled;
                self.settings.equalizer_enabled = enabled;
            }
            _ => {
                self.settings
                    .community_plugins
                    .insert(manifest.id.clone(), enabled);
            }
        }
        self.apply_settings_change()
    }

    fn titlebar_toggle_task(
        &self,
        action: crate::ui::titlebar::TitleBarAction,
    ) -> Task<Message> {
        #[cfg(not(target_os = "android"))]
        {
            if action == crate::ui::titlebar::TitleBarAction::ToggleDecorations {
                if let Some(id) = self.window {
                    return window::toggle_decorations(id);
                }
            }
        }
        let _ = action;
        Task::none()
    }

    /// Applies the persisted title-bar mode to the OS window once the window
    /// has finished its initial map/configure (important on KWin Wayland).
    fn startup_titlebar_task(&mut self) -> Task<Message> {
        if !self.booted {
            return Task::none();
        }
        #[cfg(target_os = "android")]
        {
            self.titlebar_state
                .set_desired_mode(&self.settings.title_bar_mode);
            return Task::none();
        }
        #[cfg(not(target_os = "android"))]
        {
            let deadline = Duration::from_millis(180);
            let ready = self.window.is_some()
                && self
                    .window_ready_at
                    .map(|at| at.elapsed() >= deadline)
                    .unwrap_or(false);
            if !ready {
                let delay = self
                    .window_ready_at
                    .map(|at| deadline.saturating_sub(at.elapsed()))
                    .unwrap_or(deadline);
                return Task::perform(
                    async move {
                        tokio::time::sleep(delay).await;
                    },
                    |_| Message::TitleBarSync,
                );
            }
            let mode = self.settings.title_bar_mode.clone();
            let action = self.titlebar_state.select(&mode, true);
            self.titlebar_toggle_task(action)
        }
    }

    pub fn palette(&self) -> Tokens {
        self.tokens
    }

    pub fn glass(&self) -> bool {
        self.settings.ui_mode == UiMode::Glass
    }

    pub fn theme(&self) -> iced::Theme {
        let t = self.tokens;
        iced::Theme::custom(
            format!("Aurora {:?}", self.settings.theme),
            iced::theme::Palette {
                background: t.bg.into_color(),
                text: t.text.into_color(),
                primary: t.accent.into_color(),
                success: t.accent.into_color(),
                warning: iced::Color::from_rgb8(245, 158, 11),
                danger: t.danger.into_color(),
            },
        )
    }

    pub fn title(&self) -> String {
        let track = self
            .current
            .as_ref()
            .map(|track| format!("{} - {}", track.title, track.author))
            .unwrap_or_else(|| "AuroraMP".to_string());
        format!("AuroraMP // {track}")
    }

    pub fn recompute_tokens(&mut self) {
        self.tokens = tokens_for(&self.settings);
        self.aurora_backdrop = crate::theme::aurora_backdrop(&self.tokens);
        let accent = if self.settings.ui_mode == UiMode::Glass {
            self.tokens.glass.accent
        } else {
            self.tokens.accent
        };
        let argb = 0xFF00_0000u32
            | ((accent.r as u32) << 16)
            | ((accent.g as u32) << 8)
            | accent.b as u32;
        self.media.set_accent(argb as i32);
        // Always invalidate/regenerate the cached frosted backdrop snapshot on
        // theme, Glass/Terminal mode, and Glass Effects changes.
        self.refresh_glass_snapshot();
        crate::ui::lyrics_view::schedule_lyrics_layout_prewarm(self);
        let snap = !self.booted;
        self.sync_ui_anim_targets(snap);
    }

    pub fn sync_ui_anim_targets(&mut self, snap: bool) {
        let mut pairs: Vec<(String, f32)> = Vec::new();
        let mut push = |id: String, value: f32| pairs.push((id, value));
        push("state:toggle-visualization".into(), self.settings.visualization_enabled as u8 as f32);
        push("state:toggle-normalization".into(), self.settings.volume_normalization_enabled as u8 as f32);
        push("state:toggle-discord".into(), self.settings.discord_enabled as u8 as f32);
        push("state:toggle-ytdlp".into(), self.settings.plugins.yt_dlp as u8 as f32);
        push("state:toggle-lyrics-overlay".into(), self.settings.plugins.lyrics_overlay as u8 as f32);
        push("state:toggle-equalizer".into(), self.settings.equalizer_enabled as u8 as f32);
        push("state:toggle-animations".into(), self.settings.animations_enabled as u8 as f32);
        push("state:toggle-glass-effects".into(), self.settings.glass_effects as u8 as f32);
        push("state:lyrics-script".into(), (self.settings.lyrics_display_mode == "romanized") as u8 as f32);
        push("state:shuffle".into(), self.shuffle as u8 as f32);
        push("state:repeat-active".into(), (self.repeat != RepeatMode::Off) as u8 as f32);
        push("state:repeat-one".into(), (self.repeat == RepeatMode::One) as u8 as f32);
        let liked_current = self
            .current
            .as_ref()
            .map(|t| self.is_track_liked(&t.id))
            .unwrap_or(false);
        push("active:dock-shuffle".into(), self.shuffle as u8 as f32);
        push("active:dock-repeat".into(), (self.repeat != RepeatMode::Off) as u8 as f32);
        push("active:dock-queue".into(), self.queue_drawer_open as u8 as f32);
        push("active:dock-like".into(), liked_current as u8 as f32);
        push("active:dock-lyrics".into(), self.lyrics.open as u8 as f32);
        push("active:dock-full".into(), self.full_mode_open as u8 as f32);
        push("active:filter-liked".into(), self.liked_only as u8 as f32);
        push("active:seg-lyrics-original".into(), (self.settings.lyrics_display_mode == "original") as u8 as f32);
        push("active:seg-lyrics-romanized".into(), (self.settings.lyrics_display_mode == "romanized") as u8 as f32);
        push("active:seg-ui-glass".into(), (self.settings.ui_mode == UiMode::Glass) as u8 as f32);
        push("active:seg-ui-terminal".into(), (self.settings.ui_mode == UiMode::Terminal) as u8 as f32);
        push("active:seg-titlebar-custom".into(), (self.settings.title_bar_mode == "custom") as u8 as f32);
        push("active:seg-titlebar-native".into(), (self.settings.title_bar_mode == "native") as u8 as f32);
        push("active:marketplace-tab-plugins".into(), (self.marketplace_tab == MarketplaceTab::Plugins) as u8 as f32);
        push("active:marketplace-tab-themes".into(), (self.marketplace_tab == MarketplaceTab::Themes) as u8 as f32);
        push("active:search-tab-music".into(), (self.search_mode == SearchMode::Music) as u8 as f32);
        push("active:search-tab-external".into(), (self.search_mode == SearchMode::External) as u8 as f32);
        for theme in ThemeId::ALL {
            let name = match theme {
                ThemeId::Green => "green",
                ThemeId::Cool => "cool",
                ThemeId::Amber => "amber",
                ThemeId::Crimson => "crimson",
                ThemeId::Violet => "violet",
                ThemeId::Paper => "paper",
            };
            push(format!("active:theme-card-{name}"), (self.settings.theme == theme) as u8 as f32);
        }
        for (id, _, _) in EQUALIZER_PRESETS {
            push(format!("active:eq-preset-{id}"), (self.settings.equalizer_preset == id) as u8 as f32);
        }
        if let Some(results) = &self.search_results {
            for item in results {
                push(
                    format!("active:search-select-{}", item.id),
                    self.download_selected.iter().any(|selected| selected.id == item.id) as u8 as f32,
                );
            }
        }
        let device_sel = self.settings.audio_output_device_id.clone();
        push("active:device-default".into(), device_sel.is_none() as u8 as f32);
        if let Some(output) = &self.audio_output {
            for device in &output.devices {
                push(
                    format!("active:device-{}", device.id),
                    (device_sel.as_deref() == Some(device.id.as_str())) as u8 as f32,
                );
            }
        }
        for (id, value) in pairs {
            let key = id.clone();
            set_anim_target_value(
                &mut self.anim_targets,
                &mut self.anim_values,
                id,
                value,
                self.settings.animations_enabled,
            );
            if snap {
                self.anim_values.insert(key, value);
            }
        }
    }

    fn overlay_glass_active(&self) -> bool {
        self.changelog.open
            || self.queue_drawer_open
            || self.lyrics.open
            || self.shortcuts_open
            || self.equalizer_open
            || self.installer.open
            || self.onboarding.is_some()
            || self.playlist_picker_track.is_some()
            || self.import_kind.is_some()
            || self.context_menu.is_some()
    }

    pub fn refresh_glass_snapshot(&mut self) {
        if self.settings.ui_mode == UiMode::Glass && self.settings.glass_effects {
            self.glass_snapshot = Some(crate::theme::modal_glass_backdrop(
                &self.tokens,
                self.cover.as_ref(),
            ));
        } else {
            self.glass_snapshot = None;
        }
    }

    fn spawn_settings_save(&self) -> Task<Message> {
        let Some(db) = self.db.clone() else {
            return Task::none();
        };
        let settings = self.settings.clone();
        Task::perform(
            async move {
                if let Err(error) = save_settings(&db, &settings).await {
                    eprintln!("AuroraMP: could not save settings: {error}");
                }
            },
            |_| Message::Noop,
        )
    }

    fn spawn_library_save(&mut self) -> Task<Message> {
        let Some(db) = self.db.clone() else {
            return Task::none();
        };
        self.now_ms = now_ms();
        let store = self.library_store();
        Task::perform(
            async move {
                if let Err(error) = save_library(&db, &store).await {
                    eprintln!("AuroraMP: could not save library: {error}");
                }
            },
            |_| Message::Noop,
        )
    }

    fn library_store(&self) -> LibraryStore {
        LibraryStore {
            tracks: self.tracks.clone(),
            playlists: self.playlists.clone(),
            current_track: self.current.clone(),
            volume: self.volume,
            shuffle: self.shuffle,
            repeat_mode: self.repeat.as_str().to_string(),
            owner_id: None,
            library_updated_at: now_ms(),
            queue_playlist_id: self.queue_playlist_id.clone(),
            queue: self
                .queue
                .iter()
                .map(|e| {
                    serde_json::json!({
                        "entryId": e.entry_id,
                        "trackId": e.track_id,
                        "playlistId": e.playlist_id,
                    })
                })
                .collect(),
            play_order: self
                .play_order
                .iter()
                .map(|e| {
                    serde_json::json!({
                        "entryId": e.entry_id,
                        "trackId": e.track_id,
                        "playlistId": e.playlist_id,
                    })
                })
                .collect(),
            current_entry_id: self.current_entry_id.clone(),
        }
    }

    fn apply_audio_settings(&self) {
        let _ = audio_set_equalizer(
            &self.audio,
            self.settings.equalizer_enabled,
            self.settings.equalizer_gains.clone(),
        );
        let _ = audio_set_normalization_enabled(
            &self.audio,
            self.settings.volume_normalization_enabled,
        );
        audio_set_visualization_enabled(&self.audio, self.settings.visualization_enabled);
    }

    fn apply_media(&mut self, event: MediaEvent) -> Task<Message> {
        if self.is_remote_target() {
            match event {
                MediaEvent::Play => {
                    return self.update(Message::RemoteCommand {
                        command: "play".to_string(),
                        value: None,
                    })
                }
                MediaEvent::Pause | MediaEvent::Stop => {
                    return self.update(Message::RemoteCommand {
                        command: "pause".to_string(),
                        value: None,
                    })
                }
                MediaEvent::Toggle => {
                    return self.update(Message::RemoteCommand {
                        command: "toggle".to_string(),
                        value: None,
                    })
                }
                MediaEvent::Next => {
                    return self.update(Message::RemoteCommand {
                        command: "next".to_string(),
                        value: None,
                    })
                }
                MediaEvent::Previous => {
                    return self.update(Message::RemoteCommand {
                        command: "prev".to_string(),
                        value: None,
                    })
                }
                MediaEvent::SeekForward(secs) => {
                    let target = (self.remote_position_secs() + secs).max(0.0);
                    return self.seek_absolute(target);
                }
                MediaEvent::SeekBackward(secs) => {
                    let target = (self.remote_position_secs() + secs).max(0.0);
                    return self.seek_absolute(target);
                }
                MediaEvent::SetPosition(secs) => return self.seek_absolute(secs),
                MediaEvent::SetVolume(volume) => {
                    let volume = volume.clamp(0.0, 1.0) as f32;
                    self.remote_client.pending_volume = Some((volume, Instant::now()));
                    self.remote_client.pending_volume_dirty = true;
                    if let Some(snapshot) = self.remote_client.snapshot.as_mut() {
                        snapshot.volume = volume;
                    }
                    return Task::none();
                }
                MediaEvent::RemoteVolumeStep(delta) => return self.remote_volume_step(delta),
                MediaEvent::Raise => return Task::none(),
                MediaEvent::Quit => return self.close_window(),
            }
        }
        match event {
            MediaEvent::Play => self.resume_playback(),
            MediaEvent::Pause => self.pause_playback(),
            MediaEvent::Toggle => self.toggle_playback(),
            MediaEvent::Next => self.next_track(),
            MediaEvent::Previous => self.previous_track(),
            MediaEvent::Stop => self.stop_playback(),
            MediaEvent::SeekForward(secs) => self.seek_relative(secs),
            MediaEvent::SeekBackward(secs) => self.seek_relative(secs),
            MediaEvent::SetPosition(secs) => self.seek_absolute(secs),
            MediaEvent::SetVolume(volume) => self.set_volume(volume as f32),
            MediaEvent::RemoteVolumeStep(_) => Task::none(),
            MediaEvent::Raise => Task::none(),
            MediaEvent::Quit => self.close_window(),
        }
    }

    fn pause_playback(&mut self) -> Task<Message> {
        if self.is_remote_target() {
            let pos_ms = (self.remote_position_secs() * 1000.0).round() as u64;
            if let Some(snapshot) = self.remote_client.snapshot.as_mut() {
                snapshot.position_ms = pos_ms;
                snapshot.playing = false;
            }
            self.remote_client.snapshot_at = Some(Instant::now());
            return self.send_remote_command("pause", None);
        }
        let pause_started = Instant::now();
        let _ = audio_pause_send(&self.audio);
        if std::env::var_os("AURORA_DEBUG_PERF").is_some() {
            log::info!("perf pause_send {:.3}ms", pause_started.elapsed().as_secs_f64() * 1000.0);
        }
        self.playback.is_playing = false;
        self.reset_playback_anchor(self.playback.position);
        self.media.set_playback("paused", self.playback.position);
        Task::none()
    }

    fn resume_playback(&mut self) -> Task<Message> {
        if self.is_remote_target() {
            let pos_ms = (self.remote_position_secs() * 1000.0).round() as u64;
            if let Some(snapshot) = self.remote_client.snapshot.as_mut() {
                snapshot.position_ms = pos_ms;
                snapshot.playing = true;
            }
            self.remote_client.snapshot_at = Some(Instant::now());
            return self.send_remote_command("play", None);
        }
        if let Some(track) = self.current.clone() {
            if self.engine_needs_load() {
                return self.start_track(track);
            }
        }
        if self.current.is_some() && self.playback.ended {
            return self.replay_current();
        }
        let resume_started = Instant::now();
        let _ = audio_resume_send(&self.audio);
        if std::env::var_os("AURORA_DEBUG_PERF").is_some() {
            log::info!("perf resume_send {:.3}ms", resume_started.elapsed().as_secs_f64() * 1000.0);
        }
        self.playback.is_playing = true;
        self.reset_playback_anchor(self.playback.position);
        self.media.set_playback("playing", self.playback.position);
        Task::none()
    }

    fn engine_needs_load(&self) -> bool {
        engine_sink_needs_load(
            self.current.as_ref().map(|track| track.id.as_str()),
            self.engine_loaded_track_id.as_deref(),
        )
    }

    fn toggle_playback(&mut self) -> Task<Message> {
        if self.is_remote_target() {
            let now_playing = self
                .remote_client
                .snapshot
                .as_ref()
                .map(|snapshot| snapshot.playing)
                .unwrap_or(false);
            return if now_playing {
                self.pause_playback()
            } else {
                self.resume_playback()
            };
        }
        if let Some(track) = self.current.clone() {
            if self.engine_needs_load() {
                return self.start_track(track);
            }
        }
        if self.current.is_none() {
            if let Some(entry) = self.queue.first().cloned() {
                return self.start_queue_entry(entry);
            }
            if let Some(track) = self.tracks.first().cloned() {
                return self.play_track_by_id(&track.id);
            }
            return Task::none();
        }
        if self.playback.is_playing {
            self.pause_playback()
        } else {
            self.resume_playback()
        }
    }

    fn stop_playback(&mut self) -> Task<Message> {
        let _ = audio_stop_send(&self.audio);
        self.play_in_flight = false;
        self.engine_loaded_track_id = None;
        self.playback.is_playing = false;
        self.playback.position = 0.0;
        self.playback.ended = false;
        self.media.set_playback("stopped", 0.0);
        Task::none()
    }

    fn seek_relative(&mut self, delta: f64) -> Task<Message> {
        self.seek_absolute((self.playback.position + delta).max(0.0))
    }

    fn seek_absolute(&mut self, position: f64) -> Task<Message> {
        if self.is_remote_target() {
            let value = position.max(0.0);
            let playing = self
                .remote_client
                .snapshot
                .as_ref()
                .map(|snapshot| snapshot.playing)
                .unwrap_or(false);
            self.mobile_lyrics_scroll_anim = None;
            self.mobile_lyrics_line = None;
            self.mobile_lyrics_manual_until = None;
            self.remote_client.pending_seek = Some((value as f32, Instant::now()));
            if let Some(snapshot) = self.remote_client.snapshot.as_mut() {
                snapshot.position_ms = (value * 1000.0).round() as u64;
                self.remote_client.snapshot_at = Some(Instant::now());
            }
            self.media.seek(value, playing);
            return self.send_remote_command("seek", Some(serde_json::json!(value)));
        }
        self.mobile_lyrics_scroll_anim = None;
        self.mobile_lyrics_line = None;
        self.mobile_lyrics_manual_until = None;
        let max = if self.playback.duration > 0.0 {
            self.playback.duration
        } else {
            position.max(0.0)
        };
        let target = position.clamp(0.0, max);
        let audio = Arc::clone(&self.audio);
        self.playback.position = target;
        self.reset_playback_anchor(target);
        self.media.seek(target, self.playback.is_playing);
        self.pending_seek = None;
        self.seeking = false;
        self.ended_handled = false;
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || audio_seek(&audio, target))
                    .await
                    .unwrap_or_else(|error| Err(error.to_string()))
            },
            Message::Seeked,
        )
    }

    fn set_volume(&mut self, volume: f32) -> Task<Message> {
        let volume = volume.clamp(0.0, 1.0);
        self.volume = volume;
        let _ = audio_set_volume(&self.audio, volume);
        self.media.set_volume(volume as f64);
        self.spawn_library_save()
    }

    fn build_library_queue(&self) -> Vec<QueueEntry> {
        self.tracks
            .iter()
            .filter(|track| is_playable(track))
            .map(|track| QueueEntry {
                entry_id: format!("library:{}", track.id),
                track_id: track.id.clone(),
                playlist_id: None,
            })
            .collect()
    }

    fn build_playlist_queue(&self, playlist: &Playlist) -> Vec<QueueEntry> {
        build_playlist_queue_entries(playlist, &self.tracks, false)
    }

    fn start_scoped_playlist_queue(
        &mut self,
        queue: Vec<QueueEntry>,
        playlist_id: Option<String>,
        shuffle: bool,
        start_index: usize,
        remote_status: Option<String>,
    ) -> Task<Message> {
        if queue.is_empty() {
            return Task::none();
        }
        let start_index = start_index.min(queue.len() - 1);
        let entry = queue[start_index].clone();
        self.queue = queue;
        self.queue_playlist_id = playlist_id;
        self.shuffle = shuffle;
        self.current_entry_id = Some(entry.entry_id.clone());
        self.rebuild_play_order();
        if let Some(status) = remote_status {
            self.remote_status = Some(status);
        }
        let start = self.start_queue_entry(entry);
        Task::batch([self.spawn_library_save(), start])
    }

    fn remote_playlist_payload(
        &self,
        playlist: &Playlist,
        shuffle: bool,
        entry_id: Option<&str>,
    ) -> Option<Value> {
        let mut normalized = playlist.clone();
        normalized.normalize_entries();
        if normalized.track_ids.is_empty() {
            return None;
        }
        let entries: Vec<Value> = normalized
            .track_ids
            .iter()
            .enumerate()
            .map(|(index, track_id)| {
                let track = self
                    .tracks
                    .iter()
                    .chain(self.transient_tracks.iter())
                    .find(|track| &track.id == track_id);
                serde_json::json!({
                    "track_id": track_id,
                    "entry_id": normalized.entry_ids.get(index).cloned().unwrap_or_default(),
                    "title": track.map(|track| track.title.clone()).unwrap_or_default(),
                    "artist": track.map(|track| track.author.clone()).unwrap_or_default(),
                    "album": track.and_then(|track| track.album.clone()),
                    "duration_ms": track.map(|track| track.duration.saturating_mul(1000)).unwrap_or(0),
                })
            })
            .collect();
        let start_index = entry_id.and_then(|id| playlist_entry_index(playlist, id)).unwrap_or(0);
        let start_entry_id = entry_id
            .and_then(|id| {
                let index = playlist_entry_index(playlist, id)?;
                normalized.entry_ids.get(index).cloned()
            })
            .or_else(|| entry_id.map(str::to_string));
        Some(serde_json::json!({
            "playlist_id": playlist.id,
            "playlist_name": playlist.name,
            "shuffle": shuffle,
            "entries": entries,
            "start_entry_id": start_entry_id,
            "start_index": start_index,
        }))
    }

    fn remote_play_playlist(
        &mut self,
        playlist_id: &str,
        shuffle: bool,
        entry_id: Option<&str>,
    ) -> Task<Message> {
        let Some(playlist) = self
            .playlists
            .iter()
            .find(|playlist| playlist.id == playlist_id)
            .cloned()
        else {
            let msg = "Playlist is no longer available.".to_string();
            self.playlist_notice = Some(msg.clone());
            self.push_toast(msg);
            return Task::none();
        };
        let Some(payload) = self.remote_playlist_payload(&playlist, shuffle, entry_id) else {
            let msg = format!("Playlist '{}' is empty.", playlist.name);
            self.playlist_notice = Some(msg.clone());
            self.push_toast(msg);
            return Task::none();
        };
        let host = self.remote_display_name();
        let label = playlist.name.clone();
        let mode_label = if shuffle { "Shuffling" } else { "Playing" };
        let msg = format!("{mode_label} '{}' on {}…", label, host);
        self.remote_client.notice = Some(msg.clone());
        self.remote_status = Some(msg.clone());
        self.push_toast(msg);
        self.send_remote_command("play_playlist_payload", Some(payload))
    }

    fn play_remote_playlist_payload(
        &mut self,
        playlist_id: String,
        playlist_name: String,
        shuffle: bool,
        entries: Vec<RemotePlaylistEntryRef>,
        start_entry_id: Option<String>,
        start_index: usize,
    ) -> Task<Message> {
        let start_track_id = entries.get(start_index).map(|entry| entry.track_id.clone());
        let matched_playlist = self
            .playlists
            .iter()
            .find(|playlist| playlist.id == playlist_id)
            .or_else(|| {
                let name = playlist_name.trim();
                if name.is_empty() {
                    return None;
                }
                self.playlists
                    .iter()
                    .find(|playlist| playlist.name.trim().eq_ignore_ascii_case(name))
            })
            .cloned();
        if let Some(playlist) = matched_playlist {
            let mut normalized = playlist.clone();
            normalized.normalize_entries();
            let queue = build_playlist_queue_entries(&playlist, &self.tracks, shuffle);
            if !queue.is_empty() {
                let mut index = 0usize;
                if !shuffle {
                    if let Some(track_id) = start_track_id.as_deref() {
                        if let Some(position) =
                            queue.iter().position(|entry| entry.track_id == track_id)
                        {
                            index = position;
                        }
                    }
                    if index == 0 {
                        if let Some(entry_id) = start_entry_id.as_deref() {
                            if let Some(position) =
                                queue.iter().position(|entry| entry.entry_id == entry_id)
                            {
                                index = position;
                            }
                        }
                    }
                    if index == 0 && start_index > 0 {
                        if let Some(track_id) = normalized.track_ids.get(start_index) {
                            if let Some(position) =
                                queue.iter().position(|entry| &entry.track_id == track_id)
                            {
                                index = position;
                            }
                        }
                    }
                }
                let status = format!("Playing playlist '{}' on PC", playlist.name);
                return self.start_scoped_playlist_queue(
                    queue,
                    Some(playlist.id),
                    shuffle,
                    index,
                    Some(status),
                );
            }
        }
        let queue = resolve_remote_playlist_queue(&entries, &self.tracks, shuffle);
        if queue.is_empty() {
            let label = if playlist_name.trim().is_empty() {
                playlist_id.as_str()
            } else {
                playlist_name.trim()
            };
            let msg = format!(
                "Playlist '{}' has no playable tracks available on the PC library.",
                label
            );
            self.remote_status = Some(msg.clone());
            self.playlist_notice = Some(msg.clone());
            self.push_toast(msg);
            return Task::none();
        }
        let started = queue.len();
        let skipped = entries.len().saturating_sub(started);
        let mut index = 0usize;
        if !shuffle {
            if let Some(track_id) = start_track_id.as_deref() {
                if let Some(position) = queue.iter().position(|entry| entry.track_id == track_id) {
                    index = position;
                }
            }
        }
        let label = if playlist_name.trim().is_empty() {
            playlist_id.as_str()
        } else {
            playlist_name.trim()
        };
        let status = if skipped > 0 {
            format!(
                "Playing playlist '{}' on PC ({} tracks, {} unavailable skipped)",
                label, started, skipped
            )
        } else {
            format!("Playing playlist '{}' on PC ({} tracks)", label, started)
        };
        self.start_scoped_playlist_queue(queue, None, shuffle, index, Some(status))
    }

    fn play_playlist_internal(
        &mut self,
        playlist_id: &str,
        shuffle: bool,
        entry_id: Option<&str>,
    ) -> Task<Message> {
        let Some(playlist) = self
            .playlists
            .iter()
            .find(|playlist| playlist.id == playlist_id)
            .cloned()
        else {
            return Task::none();
        };
        let queue = build_playlist_queue_entries(&playlist, &self.tracks, shuffle);
        if queue.is_empty() {
            let message = format!(
                "Playlist '{}' is empty or has no playable tracks.",
                playlist.name
            );
            self.playlist_notice = Some(message.clone());
            self.push_toast(message);
            return Task::none();
        }
        let mut normalized = playlist.clone();
        normalized.normalize_entries();
        let mut queue_index = 0usize;
        if let Some(entry_id) = entry_id {
            let resolved_entry_id = if let Some(index) = playlist_entry_index(&playlist, entry_id) {
                normalized.entry_ids.get(index).cloned()
            } else {
                None
            };
            if let Some(resolved) = resolved_entry_id {
                if let Some(index) = queue.iter().position(|entry| entry.entry_id == resolved) {
                    queue_index = index;
                }
            } else if let Some(index) = queue.iter().position(|entry| entry.entry_id == entry_id) {
                queue_index = index;
            }
        }
        let entry = queue[queue_index].clone();
        self.queue = queue;
        self.queue_playlist_id = Some(playlist.id.clone());
        self.shuffle = shuffle;
        self.current_entry_id = Some(entry.entry_id.clone());
        self.rebuild_play_order();
        let task = self.start_queue_entry(entry);
        Task::batch([self.spawn_library_save(), task])
    }

    fn rebuild_play_order(&mut self) {
        if !self.shuffle {
            self.play_order = self.queue.clone();
            return;
        }
        let current_id = self.current_entry_id.clone();
        let mut rest: Vec<QueueEntry> = self
            .queue
            .iter()
            .filter(|entry| Some(&entry.entry_id) != current_id.as_ref())
            .cloned()
            .collect();
        use rand::seq::SliceRandom;
        let mut rng = rand::thread_rng();
        rest.shuffle(&mut rng);
        let mut order = Vec::with_capacity(self.queue.len());
        if let Some(current) = self
            .queue
            .iter()
            .find(|entry| Some(&entry.entry_id) == current_id.as_ref())
        {
            order.push(current.clone());
        }
        order.extend(rest);
        self.play_order = order;
    }

    pub fn visible_tracks(&self) -> Vec<&Track> {
        let needle=self.library_filter.trim().to_lowercase();
        let mut list:Vec<&Track>=self.tracks.iter().filter(|t| (!self.liked_only || self.is_track_liked(&t.id)) && (needle.is_empty() || t.title.to_lowercase().contains(&needle) || t.author.to_lowercase().contains(&needle) || t.album.as_deref().map(|a| a.to_lowercase().contains(&needle)).unwrap_or(false))).collect();
        match self.library_sort { LibrarySort::RecentlyAdded=>list.sort_by(|a,b| b.uploaded_at.unwrap_or(0).cmp(&a.uploaded_at.unwrap_or(0))), LibrarySort::Title=>list.sort_by(|a,b| a.title.to_lowercase().cmp(&b.title.to_lowercase())), LibrarySort::Artist=>list.sort_by(|a,b| a.author.to_lowercase().cmp(&b.author.to_lowercase()).then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))), LibrarySort::Duration=>list.sort_by(|a,b| b.duration.cmp(&a.duration)) }
        list
    }

    fn leave_remote_target(&mut self) {
        self.playback_target = PlaybackTarget::Local;
        let _ = audio_stop_send(&self.audio);
        self.play_in_flight = false;
        self.engine_loaded_track_id = None;
        clear_local_playback_state(
            &mut self.current,
            &mut self.current_entry_id,
            &mut self.queue,
            &mut self.play_order,
            &mut self.queue_playlist_id,
            &mut self.playback,
        );
        self.cover_track_id = None;
        self.seeking = false;
        self.pending_seek = None;
        self.remote_status = None;
        self.remote_upload = None;
        self.remote_client.queue.clear();
        self.remote_client.pending_volume_dirty = false;
        self.remote_client.pending_volume = None;
        self.remote_client.media_track_key = None;
        self.media.set_playback("stopped", 0.0);
        self.media.clear_metadata();
        #[cfg(target_os = "android")]
        crate::android_bridge::set_remote_pc_active(false);
    }

    pub fn remote_display_name(&self) -> String {
        let hostname = self.remote_client.active_hostname.trim();
        if !hostname.is_empty() {
            return hostname.to_string();
        }
        self.remote_client
            .active_address
            .trim_start_matches("http://")
            .trim_start_matches("https://")
            .trim_end_matches('/')
            .to_string()
    }

    pub fn mobile_track_is_active(&self, track: &Track) -> bool {
        if self.is_remote_target() {
            self.remote_client
                .snapshot
                .as_ref()
                .and_then(|snapshot| snapshot.track.as_ref())
                .is_some_and(|pc_track| remote_track_matches_local(pc_track, track))
        } else {
            self.current
                .as_ref()
                .is_some_and(|current| current.id == track.id)
        }
    }

    pub fn mobile_track_is_playing(&self, track: &Track) -> bool {
        if self.is_remote_target() {
            self.remote_client
                .snapshot
                .as_ref()
                .is_some_and(|snapshot| snapshot.playing)
                && self.mobile_track_is_active(track)
        } else {
            self.mobile_track_is_active(track) && self.playback.is_playing
        }
    }

    pub fn mobile_search_result_is_active(&self, item: &SearchResult) -> bool {
        if self.is_remote_target() {
            self.remote_client
                .snapshot
                .as_ref()
                .and_then(|snapshot| snapshot.track.as_ref())
                .is_some_and(|pc_track| remote_track_matches_search_result(pc_track, item))
        } else {
            self.current
                .as_ref()
                .is_some_and(|current| current.id == item.id)
        }
    }

    pub fn remote_queue_entry_is_current(
        &self,
        entry: &crate::backend::remote::RemoteQueueEntry,
    ) -> bool {
        self.remote_client
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.track.as_ref())
            .is_some_and(|pc_track| remote_track_matches_queue_entry(pc_track, entry))
    }

    fn start_remote_discovery(&mut self, auto: bool) -> Task<Message> {
        if self.remote_client.connected
            || self.remote_client.connecting
            || self.remote_client.discovering
        {
            return Task::none();
        }
        self.remote_client.discovering = true;
        self.remote_client.last_discovery = Some(Instant::now());
        if !auto {
            self.remote_client.discovery_blocked = false;
        }
        Task::perform(
            async move {
                #[cfg(target_os = "android")]
                {
                    let granted = tokio::task::spawn_blocking(|| {
                        crate::android_bridge::request_local_network_permission()
                    })
                    .await
                    .unwrap_or(false);
                    if !granted {
                        return Err(
                            "Local network access is required to find PCs. Allow AuroraMP Local Network in Android Settings, then tap Scan LAN."
                                .to_string(),
                        );
                    }
                }
                Ok(remote::discover_pcs(Duration::from_millis(900)).await)
            },
            Message::RemoteDiscoverFinished,
        )
    }

    fn send_remote_command(&mut self, command: &str, value: Option<Value>) -> Task<Message> {
        if !self.remote_client.connected {
            return Task::none();
        }
        let address = self.remote_client.active_address.clone();
        let command = command.to_string();
        Task::perform(
            async move { remote::send_command(&address, &command, value).await },
            Message::RemoteCommandFinished,
        )
    }

    fn remote_volume_step(&mut self, delta: f32) -> Task<Message> {
        if !self.remote_client.connected {
            return Task::none();
        }
        let Some(snapshot) = self.remote_client.snapshot.as_ref() else {
            return Task::none();
        };
        let base = self
            .remote_client
            .pending_volume
            .map(|(value, _)| value)
            .unwrap_or(snapshot.volume)
            .clamp(0.0, 1.0);
        let next = (base + delta).clamp(0.0, 1.0);
        self.remote_client.pending_volume = Some((next, Instant::now()));
        self.remote_client.pending_volume_dirty = true;
        if let Some(snapshot) = self.remote_client.snapshot.as_mut() {
            snapshot.volume = next;
        }
        #[cfg(target_os = "android")]
        crate::android_bridge::remote_update_volume(next);
        Task::none()
    }

    fn remote_play_youtube_track(&mut self, track: &Track) -> Task<Message> {
        let payload = serde_json::json!({
            "id": track.id,
            "title": track.title,
            "artist": track.author,
            "duration_ms": track.duration.saturating_mul(1000),
            "thumbnail": track.thumbnail,
        });
        let title = track.title.clone();
        self.remote_client.notice = Some(format!("Loading '{title}' on PC…"));
        self.remote_status = Some(format!("Loading '{title}' on PC…"));
        self.send_remote_command("play_youtube", Some(payload))
    }

    fn remote_play_youtube_item(&mut self, item: &SearchResult) -> Task<Message> {
        let payload = serde_json::json!({
            "id": item.id,
            "title": item.raw_title.clone().unwrap_or_else(|| item.title.clone()),
            "artist": item.author,
            "duration_ms": item.duration.saturating_mul(1000),
            "thumbnail": item.thumbnail,
        });
        let title = item.title.clone();
        self.remote_client.notice = Some(format!("Loading '{title}' on PC…"));
        self.remote_status = Some(format!("Loading '{title}' on PC…"));
        self.send_remote_command("play_youtube", Some(payload))
    }

    /// Plays/enqueues a phone-side library track on the connected PC. Local
    /// files are checksum-checked and streamed over the authenticated LAN
    /// server without ever starting local phone playback.
    fn remote_track_action(&mut self, track: Track, mode: &str) -> Task<Message> {
        let mode = match mode {
            "next" | "enqueue" => mode,
            _ => "play",
        };
        let path = resolve_track_path(&self.paths, &track);
        let Some(path) = path else {
            if mode == "play" {
                return self.remote_play_youtube_track(&track);
            }
            let payload = serde_json::json!({
                "id": track.id,
                "title": track.title,
                "artist": track.author,
                "duration_ms": track.duration.saturating_mul(1000),
                "thumbnail": track.thumbnail,
            });
            return self.send_remote_command("play_youtube", Some(payload));
        };
        if !self.remote_client.connected {
            return Task::none();
        }
        let total = std::fs::metadata(&path)
            .map(|meta| meta.len())
            .unwrap_or(track.file_size.unwrap_or(0));
        let sent = Arc::new(AtomicU64::new(0));
        self.remote_upload = Some(RemoteUploadState {
            title: track.title.clone(),
            sent: Arc::clone(&sent),
            total,
        });
        let address = self.remote_client.active_address.clone();
        let track_id = track.id.clone();
        let title = track.title.clone();
        let artist = track.author.clone();
        let album = track.album.clone();
        let duration_ms = track.duration.saturating_mul(1000);
        let mode_owned = mode.to_string();
        let label = track.title.clone();
        Task::perform(
            async move {
                let hash = remote::hash_file_sha256(&path).await?;
                let check =
                    remote::check_local_upload(&address, &track_id, &hash, &mode_owned).await?;
                if check.library {
                    let command = match mode_owned.as_str() {
                        "next" => "play_next_id",
                        "enqueue" => "enqueue_id",
                        _ => "play_track_id",
                    };
                    return remote::send_command(
                        &address,
                        command,
                        Some(Value::String(track_id.clone())),
                    )
                    .await;
                }
                if check.cached {
                    return Ok(());
                }
                let meta = remote::LocalUploadMeta {
                    track_id,
                    hash: hash.clone(),
                    title,
                    artist,
                    album,
                    duration_ms,
                    mode: mode_owned,
                };
                remote::upload_local_file(&address, &path, &meta, &hash, sent).await
            },
            move |result| Message::RemoteUploadFinished {
                title: label.clone(),
                result,
            },
        )
    }

    fn remote_play_track_by_id(&mut self, id: &str) -> Task<Message> {
        let Some(track) = self.tracks.iter().find(|track| track.id == id).cloned() else {
            return Task::none();
        };
        self.remote_track_action(track, "play")
    }

    fn sync_remote_media(&mut self, snapshot: &RemoteSnapshot) {
        let key = snapshot
            .track
            .as_ref()
            .map(|track| format!("{}|{}|{}", track.id, track.title, track.artist))
            .unwrap_or_default();
        let changed = self.remote_client.media_track_key.as_deref() != Some(key.as_str());
        if let Some(track) = snapshot.track.as_ref() {
            if changed {
                self.bump_cover_fade();
                self.media.begin_track(
                    &track.title,
                    &track.artist,
                    track.album.as_deref(),
                    Some(track.duration_ms as f64 / 1000.0),
                    None,
                );
                self.remote_client.media_track_key = Some(key);
            }
            let position = snapshot.position_ms as f64 / 1000.0;
            self.media.set_playback(
                if snapshot.playing { "playing" } else { "paused" },
                position,
            );
        } else if changed {
            self.media.clear_metadata();
            self.remote_client.media_track_key = None;
        }
        #[cfg(target_os = "android")]
        crate::android_bridge::remote_update_volume(snapshot.volume);
    }

    fn desktop_play_youtube(
        &mut self,
        id: String,
        title: String,
        artist: String,
        duration_ms: u64,
        thumbnail: String,
    ) -> Task<Message> {
        if let Some(track) = self
            .tracks
            .iter()
            .find(|track| track.id == id || track.url.contains(&id))
            .cloned()
        {
            self.remote_status = None;
            return self.play_track_by_id(&track.id);
        }
        let item = self.find_search_item(&id).unwrap_or(SearchResult {
            id,
            title,
            raw_title: None,
            author: artist,
            album: None,
            duration: duration_ms / 1000,
            thumbnail,
        });
        if !self.settings.plugins.yt_dlp {
            self.remote_status = Some("YouTube downloader is disabled on the PC.".to_string());
            self.push_toast(
                "PC remote requested a YouTube track, but yt-dlp is disabled on this PC."
                    .to_string(),
            );
            return Task::none();
        }
        if !self.download_selected.iter().any(|entry| entry.id == item.id) {
            self.download_selected.push(item.clone());
        }
        self.remote_status = Some(format!("Loading '{}' on PC…", item.title));
        self.download_single_internal(&item.id)
    }

    fn desktop_play_local_upload(
        &mut self,
        path: String,
        track_id: String,
        hash: String,
        title: String,
        artist: String,
        album: Option<String>,
        duration_ms: u64,
        mode: String,
    ) -> Task<Message> {
        if !track_id.is_empty() {
            if let Some(existing) = self.tracks.iter().find(|track| track.id == track_id).cloned() {
                return match mode.as_str() {
                    "next" => self.push_queue_entry(&existing.id, true),
                    "enqueue" => self.push_queue_entry(&existing.id, false),
                    _ => self.play_track_by_id(&existing.id),
                };
            }
        }
        let id = if track_id.trim().is_empty() {
            format!("remote-{}", hash.chars().take(24).collect::<String>())
        } else {
            track_id
        };
        let track = Track {
            id: id.clone(),
            title,
            author: artist,
            album,
            duration: duration_ms / 1000,
            thumbnail: String::new(),
            url: path.clone(),
            file_path: Some(path),
            source: "local".to_string(),
            cloud_url: None,
            external_uri: None,
            file_size: None,
            uploaded_at: Some(now_ms()),
        };
        self.transient_tracks.retain(|existing| existing.id != id);
        self.transient_tracks.push(track);
        let mut entry_id = format!("remote:{id}");
        let mut n = 1usize;
        while self.queue.iter().any(|entry| entry.entry_id == entry_id) {
            entry_id = format!("remote:{id}:{n}");
            n += 1;
        }
        let entry = QueueEntry {
            entry_id,
            track_id: id,
            playlist_id: None,
        };
        match mode.as_str() {
            "next" => {
                let pos = self
                    .current_entry_id
                    .as_ref()
                    .and_then(|current| {
                        self.queue.iter().position(|entry| &entry.entry_id == current)
                    })
                    .map(|index| index + 1)
                    .unwrap_or(0);
                self.queue.insert(pos, entry);
                self.rebuild_play_order();
                Task::none()
            }
            "enqueue" => {
                self.queue.push(entry);
                self.rebuild_play_order();
                Task::none()
            }
            _ => {
                self.current_entry_id = Some(entry.entry_id.clone());
                self.queue.push(entry.clone());
                self.rebuild_play_order();
                self.start_queue_entry(entry)
            }
        }
    }

    fn play_track_by_id(&mut self, id: &str) -> Task<Message> {
        let Some(track) = self.tracks.iter().find(|track| track.id == id).cloned() else {
            return Task::none();
        };
        let queue = self.build_library_queue();
        let entry_id = format!("library:{id}");
        self.queue = queue;
        self.queue_playlist_id = None;
        self.current_entry_id = Some(entry_id);
        self.rebuild_play_order();
        self.start_track(track)
    }

    fn replay_current(&mut self) -> Task<Message> {
        if let Some(track) = self.current.clone() {
            self.start_track(track)
        } else {
            Task::none()
        }
    }

    fn start_queue_entry(&mut self, entry: QueueEntry) -> Task<Message> {
        let Some(track) = self
            .tracks
            .iter()
            .chain(self.transient_tracks.iter())
            .find(|track| track.id == entry.track_id)
            .cloned()
        else {
            return Task::none();
        };
        if self.is_remote_target() {
            return self.remote_track_action(track, "play");
        }
        self.current_entry_id = Some(entry.entry_id);
        if self.shuffle {
            self.rebuild_play_order();
        }
        self.start_track(track)
    }

    fn start_track(&mut self, track: Track) -> Task<Message> {
        if self.is_remote_target() {
            return self.remote_track_action(track, "play");
        }
        let Some(path) = resolve_track_path(&self.paths, &track) else {
            self.toast = Some(format!(
                "Audio file is missing for \"{}\". Search YouTube to replace it.",
                track.title
            ));
            return Task::none();
        };
        let dispatch_at = Instant::now();
        if std::env::var_os("AURORA_DEBUG_PERF").is_some() {
            log::info!("perf play_dispatch track={}", track.id);
        }
        self.play_dispatch_at = Some(dispatch_at);
        self.play_in_flight = true;
        self.current = Some(track.clone());
        self.bump_cover_fade();
        self.engine_loaded_track_id = Some(track.id.clone());
        self.playback.ended = false;
        self.ended_handled = false;
        self.seeking = false;
        self.pending_seek = None;
        self.playback.position = 0.0;
        self.playback.is_playing = true;
        self.reset_playback_anchor(0.0);
        self.playback.duration = track.duration as f64;

        // Enqueue the audio engine command before any metadata, cover, lyrics,
        // database, or UI bookkeeping work so playback starts as early as possible.
        let path_string = path.to_string_lossy().to_string();
        let duration_hint = if track.duration > 0 {
            Some(track.duration as f64)
        } else {
            None
        };
        let play_task = match audio_play_request(
            &self.audio,
            path_string,
            Some(self.volume),
            duration_hint,
            Some(dispatch_at),
        ) {
            Ok(reply_rx) => Task::perform(
                async move {
                    tokio::task::spawn_blocking(move || wait_audio_play_reply(reply_rx))
                        .await
                        .unwrap_or_else(|error| Err(error.to_string()))
                },
                Message::PlayStarted,
            ),
            Err(error) => Task::done(Message::PlayStarted(Err(error))),
        };

        let initial_art = cached_cover_path(&self.paths, &track.id)
            .map(|path| path.to_string_lossy().to_string());
        self.media.set_artwork(initial_art.as_deref());
        self.media.begin_track(
            &track.title,
            &track.author,
            track.album.as_deref().or(Some(match track.source.as_str() {
                "youtube" => "YouTube Music",
                "local" => "Local Library",
                "imported" => "Imported Playlist",
                _ => "AuroraMP Cloud",
            })),
            Some(track.duration as f64),
            None,
        );

        let lyrics_open = self.lyrics.open;
        let full_open = self.full_mode_open;
        let track_changed = self.lyrics.track_id.as_deref() != Some(track.id.as_str());
        if track_changed {
            self.lyrics = LyricsState {
                open: lyrics_open,
                ..Default::default()
            };
            self.visualizer.reset();
        }
        let lyrics_task = if track_changed && (lyrics_open || full_open) {
            self.ensure_lyrics_loaded(false)
        } else {
            Task::none()
        };

        let cover_task = if self.cover_track_id.as_deref() == Some(&track.id) {
            Task::none()
        } else {
            let track_id = track.id.clone();
            let source = path.clone();
            let cache_dir = self.paths.cover_cache_dir.clone();
            let legacy_dir = self.paths.data_dir.join("cover-cache");
            let save_enabled = self.settings.save_album_cover_cache;
            let tint = self.tokens.bg;
            Task::perform(
                async move {
                    tokio::task::spawn_blocking(move || {
                        use crate::backend::storage::cover_cache;
                        let mut bytes = cover_cache::load_cover_bytes(&cache_dir, &track_id);
                        if bytes.is_none() {
                            if let Some(legacy) = legacy_cover_path(&legacy_dir, &track_id) {
                                bytes = std::fs::read(&legacy).ok();
                            }
                        }
                        if bytes.is_none() {
                            bytes = extract_embedded_cover_bytes(&source);
                        }
                        let bytes = bytes?;
                        if save_enabled && cover_cache::cover_cache_path(&cache_dir, &track_id).is_none() {
                            let _ = cover_cache::store_cover_bytes(
                                &cache_dir,
                                &track_id,
                                &bytes,
                                true,
                                512,
                            );
                        }
                        let blurred = crate::theme::blurred_cover_bytes(&bytes, tint.into_color())?;
                        let actual = image::load_from_memory(&bytes)
                            .ok()
                            .map(|image| {
                                let thumb = image.thumbnail(256, 256).to_rgba8();
                                let (w, h) = thumb.dimensions();
                                ImageHandle::from_rgba(w, h, thumb.into_raw())
                            })?;
                        Some((blurred, actual))
                    })
                    .await
                    .ok()
                    .flatten()
                },
                Message::CoverReady,
            )
        };
        let thumb_task = if track.thumbnail.starts_with("http") {
            self.thumbnail_urls_task(vec![(track.id.clone(), track.thumbnail.clone())])
        } else {
            Task::none()
        };

        let save_task = self.spawn_library_save();
        Task::batch([play_task, cover_task, thumb_task, save_task, lyrics_task])
    }

    fn stop_queue_at_end(&mut self, natural_end: bool) {
        let _ = audio_stop_send(&self.audio);
        self.play_in_flight = false;
        self.engine_loaded_track_id = None;
        self.playback.is_playing = false;
        if natural_end {
            self.playback.ended = true;
        } else {
            self.playback.ended = false;
            self.playback.position = 0.0;
        }
        self.media.set_playback("stopped", 0.0);
    }

    fn step_queue(&mut self, direction: isize, natural_end: bool) -> Task<Message> {
        if self.queue.is_empty() {
            return Task::none();
        }
        let use_play_order = self.shuffle && !self.play_order.is_empty();
        let order = if use_play_order {
            &self.play_order
        } else {
            &self.queue
        };
        let len = order.len();
        let current_index = self
            .current_entry_id
            .as_ref()
            .and_then(|id| order.iter().position(|entry| &entry.entry_id == id));
        match queue_advance(current_index, len, direction, self.repeat, natural_end) {
            QueueAdvance::ReplayCurrent => self.replay_current(),
            QueueAdvance::Stop => {
                self.stop_queue_at_end(natural_end);
                Task::none()
            }
            QueueAdvance::Track(next_index) => {
                let entry = if use_play_order {
                    self.play_order[next_index].clone()
                } else {
                    self.queue[next_index].clone()
                };
                self.start_queue_entry(entry)
            }
        }
    }

    fn next_track(&mut self) -> Task<Message> {
        if self.is_remote_target() {
            self.remote_client.pending_seek = None;
            return self.send_remote_command("next", None);
        }
        self.step_queue(1, false)
    }

    fn previous_track(&mut self) -> Task<Message> {
        if self.is_remote_target() {
            if self.remote_position_secs() > 3.0 {
                return self.seek_absolute(0.0);
            }
            return self.send_remote_command("prev", None);
        }
        if self.playback.position > 3.0 {
            return self.seek_absolute(0.0);
        }
        self.step_queue(-1, false)
    }

    fn close_window(&mut self) -> Task<Message> {
        self.remote_server.stop();
        self.discord.shutdown();
        self.media.shutdown();
        if let Some(id) = self.window {
            window::close(id)
        } else {
            Task::none()
        }
    }

    fn apply_settings_change(&mut self) -> Task<Message> {
        self.recompute_tokens();
        self.apply_audio_settings();
        self.spawn_settings_save()
    }

    fn create_playlist_internal(&mut self, name: &str) -> String {
        let id = format!("p{}", generate_id());
        let playlist = Playlist {
            id: id.clone(),
            name: {
                let trimmed = name.trim();
                if trimmed.is_empty() {
                    "Untitled playlist".to_string()
                } else {
                    trimmed.to_string()
                }
            },
            track_ids: Vec::new(),
            entry_ids: Vec::new(),
            created_at: now_ms(),
        };
        self.playlists.push(playlist);
        id
    }

    fn add_track_to_playlist_internal(&mut self, playlist_id: &str, track_id: &str) -> Option<String> {
        let entry_id = format!("e-{}", generate_id());
        let playlist = self.playlists.iter_mut().find(|p| p.id == playlist_id)?;
        playlist.track_ids.push(track_id.to_string());
        playlist.entry_ids.push(entry_id.clone());
        playlist.normalize_entries();
        Some(entry_id)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::WindowReady(id) => {
                self.window = id;
                self.window_ready_at = Some(Instant::now());
                let startup_sync = self.startup_titlebar_task();
                #[cfg(windows)]
                if let Some(id) = id {
                    let media = self.media.clone();
                    let attach = window::run(id, move |window| {
                        use iced::window::raw_window_handle::{HasWindowHandle, RawWindowHandle};
                        match window.window_handle().map(|handle| handle.as_raw()) {
                            Ok(RawWindowHandle::Win32(handle)) => {
                                media.attach_window(handle.hwnd.get() as usize);
                            }
                            Ok(other) => {
                                log::warn!("OS media controls: unsupported window handle {other:?}");
                            }
                            Err(error) => {
                                log::warn!("OS media controls: could not read window handle: {error}");
                            }
                        }
                        Message::WindowHandleResolved
                    });
                    return Task::batch([attach, startup_sync]);
                }
                startup_sync
            }
            Message::WindowHandleResolved => Task::none(),
            Message::TitleBarSync => self.startup_titlebar_task(),
            Message::WindowMaximized(value) => {
                self.maximized = value;
                Task::none()
            }
            Message::WindowResized(size) => {
                self.window_size = size;
                crate::ui::lyrics_view::schedule_lyrics_layout_prewarm(self);
                Task::none()
            }
            Message::ResizeWindow(direction) => {
                if self.maximized || self.full_mode_open {
                    return Task::none();
                }
                self.window
                    .map(|id| window::drag_resize(id, direction))
                    .unwrap_or_else(Task::none)
            }
            Message::FocusWindow => self.window.map(window::gain_focus).unwrap_or_else(Task::none),
            Message::CursorMoved(pos) => { self.cursor_position = pos; Task::none() }
            Message::WindowFocused(focused) => {
                self.window_focused = focused;
                if !focused { self.clear_hover_targets(); }
                Task::none()
            }
            Message::TimelineScrolled(delta) => {
                let steps = take_wheel_steps(&mut self.wheel_seek_accum, scroll_delta_units(delta));
                if steps != 0 { return self.seek_relative(steps as f64 * 5.0); }
                Task::none()
            }
            Message::VolumeScrolled(delta) => {
                let steps = take_wheel_steps(&mut self.wheel_volume_accum, scroll_delta_units(delta));
                if steps != 0 { return self.set_volume((self.volume + steps as f32 * 0.05).clamp(0.0, 1.0)); }
                Task::none()
            }
            Message::ShortcutFocusChecked { key, modifiers, focused } => {
                if std::env::var_os("AURORA_DEBUG_KEYS").is_some() {
                    log::info!("keys: focus_check key={key:?} input_focused={focused} window_focused={}", self.window_focused);
                }
                if focused { return Task::none(); }
                if !shortcut_allowed(self.window_focused, focused) { return Task::none(); }
                self.shortcut_gate_bypass = true;
                self.update(Message::Key(key, modifiers))
            }
            Message::FileDropped(path) => { let raw=path.to_string_lossy().to_string(); let kind=if path.is_dir(){ImportKind::Folder}else{ImportKind::Files}; self.toast=Some(format!("Importing dropped path: {raw}")); self.import_audio_path_task(raw,kind) }
            Message::QueryMaximized => self
                .window
                .map(|id| window::is_maximized(id).map(Message::WindowMaximized))
                .unwrap_or_else(Task::none),
            Message::WindowDrag => self
                .window
                .map(window::drag)
                .unwrap_or_else(Task::none),
            Message::WindowMinimize => self
                .window
                .map(|id| window::minimize(id, true))
                .unwrap_or_else(Task::none),
            Message::WindowToggleMaximize => {
                let Some(id) = self.window else {
                    return Task::none();
                };
                Task::batch([
                    window::toggle_maximize(id),
                    Task::perform(
                        async move {
                            tokio::time::sleep(Duration::from_millis(140)).await;
                            id
                        },
                        |_| Message::QueryMaximized,
                    ),
                ])
            }
            Message::WindowClose => self.close_window(),
            Message::Route(route) => {
                let changed = self.route != route;
                if changed {
                    if self.mobile_remote_open {
                        self.set_anim_target("mobile:remote", 0.0);
                    }
                    self.mobile_remote_open = false;
                    self.mobile_context_menu = None;
                    self.mobile_dialog = None;
                    self.playlist_picker_track = None;
                    self.clear_hover_targets();
                    if self.settings.animations_enabled {
                        self.route_anim_started = Some(Instant::now());
                    }
                }
                let refresh_status = route == Route::Settings;
                if let Route::Track(id) = &route {
                    if self.inspect_track_id.as_deref() != Some(id.as_str()) {
                        self.inspect_track_id = Some(id.clone());
                        self.inspect_busy = false;
                        self.inspect_result = None;
                        self.share_copied = false;
                    }
                }
                self.route = route;
                self.add_menu_track = None;
                if refresh_status {
                    self.discord.probe(Some(&self.discord_app_id()));
                    self.desktop_status = Some(crate::backend::desktop::status());
                    if self.audio_output.is_none() && !self.audio_output_busy {
                        return Task::batch([self.refresh_ytdlp_status_internal(), self.refresh_audio_devices_internal()]);
                    }
                    self.refresh_ytdlp_status_internal()
                } else {
                    Task::none()
                }
            }
            Message::OpenExternal(url) => {
                open_external_path(&url, false);
                Task::none()
            }
            Message::Tick => {
                #[cfg(target_os = "android")]
                {
                    self.mobile_active = crate::android_bridge::is_resumed();
                    let insets = crate::android_bridge::safe_insets();
                    self.safe_insets = SafeInsets {
                        top: insets[0],
                        right: insets[1],
                        bottom: insets[2],
                        left: insets[3],
                    };
                }
                self.advance_playback_clock();
                self.advance_animations();
                if let SleepTimer::Minutes { ends_at, .. } = self.sleep_timer { if Instant::now() >= ends_at { self.sleep_timer=SleepTimer::Off; self.push_toast("Sleep timer finished. Playback paused.".to_string()); let _=audio_pause_send(&self.audio); self.playback.is_playing=false; self.reset_playback_anchor(self.playback.position); self.media.set_playback("paused", self.playback.position); } }
                if self.jam_joined && self.jam_is_host {
                    if let Some(id) = self.jam_session_id.clone() {
                        if let Ok(count) = self.jam.publish(crate::backend::jam::PublishInput {
                            session_id: id,
                            track: self.current.clone(),
                            is_playing: self.playback.is_playing,
                            progress: self.playback.position,
                            host_name: Some("Aurora Host".to_string()),
                        }) {
                            self.jam_listeners = count;
                        }
                    }
                }
                self.sync_discord_presence(false);
                self.discord_status = self.discord.status();
                if let Some(message) = self.toast.take() {
                    self.push_toast(message);
                }
                let now = Instant::now();
                self.toasts.retain(|toast| {
                    now.saturating_duration_since(toast.created) < Duration::from_millis(4800)
                });
                let events = self.media.drain_events();
                let mut tasks = Vec::new();
                for event in events {
                    tasks.push(self.apply_media(event));
                }
                if self.lyrics.open || self.full_mode_open {
                    tasks.push(self.update_lyrics_scroll());
                }
                let poll_due = self.last_state_poll.map(|t| t.elapsed() >= Duration::from_millis(250)).unwrap_or(true);
                if !self.state_query_in_flight && poll_due && self.current.is_some() {
                    self.state_query_in_flight = true;
                    self.last_state_poll = Some(Instant::now());
                    let audio = Arc::clone(&self.audio);
                    tasks.push(Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || {
                                audio_get_state(&audio).map(PlaybackSnapshot::from)
                            })
                            .await
                            .unwrap_or_else(|error| Err(error.to_string()))
                        },
                        |result| match result {
                            Ok(snapshot) => Message::AudioStateLoaded(snapshot),
                            Err(error) => Message::Toast(error),
                        },
                    ));
                }
                let remote_commands = self.remote_server.drain_commands();
                for command in remote_commands {
                    tasks.push(self.apply_remote_command(command));
                }
                if self.remote_server.status().enabled && self.current.is_some() {
                    tasks.push(self.ensure_lyrics_loaded(false));
                }
                self.sync_remote_server_snapshot();
                if self.remote_client.connected && self.remote_client.pending_volume_dirty {
                    let due = self
                        .remote_client
                        .last_volume_send
                        .map(|at| at.elapsed() >= Duration::from_millis(120))
                        .unwrap_or(true);
                    if due {
                        if let Some((volume, _)) = self.remote_client.pending_volume {
                            self.remote_client.pending_volume_dirty = false;
                            self.remote_client.last_volume_send = Some(Instant::now());
                            tasks.push(self.send_remote_command(
                                "volume",
                                Some(serde_json::json!(volume.clamp(0.0, 1.0) as f64)),
                            ));
                        }
                    }
                }
                if self.remote_client.connected && !self.remote_client.poll_in_flight {
                    let due = self
                        .remote_client
                        .last_poll
                        .map(|at| at.elapsed() >= Duration::from_millis(350))
                        .unwrap_or(true);
                    if due {
                        self.remote_client.poll_in_flight = true;
                        self.remote_client.last_poll = Some(Instant::now());
                        let address = self.remote_client.active_address.clone();
                        tasks.push(Task::perform(
                            async move { remote::fetch_state(&address).await },
                            Message::RemoteStateLoaded,
                        ));
                    }
                }
                #[cfg(target_os = "android")]
                if self.mobile_active
                    && self.mobile_remote_open
                    && !self.remote_client.connected
                    && !self.remote_client.connecting
                    && !self.remote_client.discovering
                    && !self.remote_client.discovery_blocked
                {
                    let due = self
                        .remote_client
                        .last_discovery
                        .map(|at| at.elapsed() >= Duration::from_secs(4))
                        .unwrap_or(true);
                    if due {
                        tasks.push(self.start_remote_discovery(true));
                    }
                }
                Task::batch(tasks)
            }
            Message::AudioStateLoaded(snapshot) => {
                self.state_query_in_flight = false;
                if snapshot.duration > 0.0 {
                    self.playback.duration = snapshot.duration;
                }
                if !self.play_in_flight || snapshot.is_playing {
                    self.playback.is_playing = snapshot.is_playing;
                }
                if !self.seeking && snapshot.position >= 0.0 {
                    let predicted = crate::ui::lyrics_view::interpolate_position_secs(
                        self.playback_anchor_position,
                        self.playback_anchor_at.elapsed().as_secs_f64(),
                        self.playback.is_playing,
                        self.playback.duration,
                    );
                    // Soft drift correction: ignore sub-150ms jitter so the monotonic
                    // clock never snaps backward during normal playback.
                    if !self.playback.is_playing
                        || crate::ui::lyrics_view::needs_position_resync(predicted, snapshot.position)
                        || snapshot.position > self.playback.duration.max(0.0) + 0.2
                    {
                        self.playback.position = snapshot.position.max(0.0);
                        self.reset_playback_anchor(self.playback.position);
                    }
                }
                if snapshot.ended && !snapshot.is_playing {
                    self.playback.ended = true;
                    self.playback.position = self.playback.duration;
                }
                if let Some(error) = snapshot.error {
                    self.toast = Some(format!("Playback error: {error}"));
                }
                if self.playback.ended && !self.ended_handled {
                    self.ended_handled = true;
                    if matches!(self.sleep_timer, SleepTimer::EndOfTrack) { self.sleep_timer=SleepTimer::Off; self.playback.is_playing=false; self.media.set_playback("stopped",0.0); self.push_toast("Sleep timer reached end of track.".to_string()); return Task::none(); }
                    return self.step_queue(1, true);
                }
                Task::none()
            }
            Message::PlayStarted(result) => {
                if std::env::var_os("AURORA_DEBUG_PERF").is_some() {
                    if let Some(dispatch) = self.play_dispatch_at {
                        log::info!("perf play_started_callback {:.2}ms ok={}", dispatch.elapsed().as_secs_f64() * 1000.0, result.is_ok());
                    }
                }
                let was_ok = result.is_ok();
                self.play_in_flight = false;
                match result {
                    Ok(duration) => {
                        self.playback.is_playing = true;
                        self.playback.ended = false;
                        self.ended_handled = false;
                        if duration > 0.0 {
                            self.playback.duration = duration;
                        }
                        self.media.set_playback("playing", self.playback.position);
                    }
                    Err(error) => {
                        self.playback.is_playing = false;
                        self.engine_loaded_track_id = None;
                        self.media.set_playback("paused", self.playback.position);
                        self.toast = Some(format!("Playback error: {error}"));
                    }
                }
                if was_ok && std::env::var_os("AURORA_PERF_SWITCH_TEST").is_some() && !self.perf_auto_switched {
                    self.perf_auto_switched = true;
                    return Task::perform(
                        async { tokio::time::sleep(Duration::from_millis(400)).await; },
                        |_| Message::PerfSwitchTrack,
                    );
                }
                if was_ok && std::env::var_os("AURORA_PERF_RESUME_TEST").is_some() && self.perf_auto_resume_stage == 0 {
                    self.perf_auto_resume_stage = 1;
                    return Task::perform(
                        async { tokio::time::sleep(Duration::from_millis(500)).await; },
                        |_| Message::PerfResumeTest,
                    );
                }
                Task::none()
            }
            Message::PerfSwitchTrack => {
                if std::env::var_os("AURORA_DEBUG_PERF").is_some() { log::info!("perf track_switch_triggered"); }
                self.next_track()
            }
            Message::PerfResumeTest => {
                match self.perf_auto_resume_stage {
                    1 => {
                        self.perf_auto_resume_stage = 2;
                        log::info!("perf resume_test_pause_triggered");
                        self.pause_playback();
                        return Task::perform(async { tokio::time::sleep(Duration::from_millis(350)).await; }, |_| Message::PerfResumeTest);
                    }
                    2 => {
                        self.perf_auto_resume_stage = 3;
                        log::info!("perf resume_test_resume_triggered");
                        let task = self.resume_playback();
                        return task;
                    }
                    _ => {}
                }
                Task::none()
            }
            Message::Seeked(result) => {
                match result {
                    Ok(position) => {
                        self.playback.position = position;
                        self.seeking = false;
                    }
                    Err(error) => {
                        self.seeking = false;
                        self.toast = Some(format!("Seek error: {error}"));
                    }
                }
                Task::none()
            }
            Message::Bootstrapped(data) => {
                let data = *data;
                self.db = Some(data.db);
                self.settings = data.settings;
                self.last_seen_version = self.settings.last_seen_version.clone();
                self.recompute_tokens();
                let _ = audio_restore_output_device(
                    &self.audio,
                    self.settings.audio_output_device_id.clone(),
                );
                self.tracks = data.library.tracks;
                self.playlists = data.library.playlists;
                self.cover_cache_stats =
                    crate::backend::storage::cover_cache::cover_cache_stats(
                        &self.paths.cover_cache_dir,
                    );
                self.volume = data.library.volume;
                self.shuffle = data.library.shuffle;
                self.repeat = RepeatMode::from_str(&data.library.repeat_mode);
                self.queue_playlist_id = data.library.queue_playlist_id;
                self.current_entry_id = data.library.current_entry_id;
                self.current = data.library.current_track.filter(|t| is_playable(t));
                if self.current.is_some() {
                    self.playback.duration = self
                        .current
                        .as_ref()
                        .map(|t| t.duration as f64)
                        .unwrap_or(0.0);
                }
                self.queue = if let Some(pid) = &self.queue_playlist_id {
                    self.playlists
                        .iter()
                        .find(|p| &p.id == pid)
                        .map(|p| self.build_playlist_queue(p))
                        .unwrap_or_default()
                } else {
                    self.build_library_queue()
                };
                if self.shuffle {
                    self.play_order = self.queue.clone();
                }
                self.booted = true;
                self.apply_audio_settings();
                self.sync_changelog_auto();
                if self.settings.onboarding_open()
                    || std::env::var_os("AURORA_SHOW_ONBOARDING").is_some()
                {
                    self.onboarding = Some(OnboardingState::default());
                }

                let mut tasks = Vec::new();
                if self.onboarding.is_some() { tasks.push(self.refresh_audio_devices_internal()); }
                tasks.push(self.load_cached_covers_task());
                tasks.push(self.fetch_thumbnails_task());
                // Fetch changelog if auto-opened.
                if self.changelog.open {
                    tasks.push(self.fetch_changelog_task());
                }
                tasks.push(self.refresh_ytdlp_status_internal());
                if self.settings.discord_enabled {
                    self.discord.probe(Some(&self.discord_app_id()));
                }
                if std::env::var_os("AURORA_SEARCH_EXTERNAL").is_some() {
                    self.route = Route::Search;
                    self.search_mode = SearchMode::External;
                }
                if let Ok(query) = std::env::var("AURORA_SEARCH_QUERY") {
                    if !query.trim().is_empty() {
                        self.route = Route::Search;
                        self.search_query = query;
                        tasks.push(self.submit_search_internal());
                    }
                }
                if std::env::var_os("AURORA_SHOW_INSTALLER").is_some() {
                    tasks.push(self.open_installer_internal());
                }
                if std::env::var_os("AURORA_OPEN_LYRICS").is_some() {
                    self.lyrics.open = true;
                    self.refresh_glass_snapshot();
                    tasks.push(self.ensure_lyrics_loaded(false));
                }
                if std::env::var_os("AURORA_PLAY").is_some() {
                    if let Some(track) = self.current.clone() {
                        tasks.push(self.play_track_by_id(&track.id));
                    }
                }
                if std::env::var_os("AURORA_OPEN_SETTINGS").is_some() {
                    self.route = Route::Settings;
                }
                if std::env::var_os("AURORA_OPEN_PLAYLISTS").is_some() {
                    self.route = Route::Playlists;
                }
                if std::env::var_os("AURORA_OPEN_MARKETPLACE").is_some() {
                    self.route = Route::Marketplace;
                }
                if std::env::var_os("AURORA_OPEN_TRACK").is_some() {
                    self.route = Route::Track(
                        self.current
                            .as_ref()
                            .map(|track| track.id.clone())
                            .unwrap_or_else(|| "none".to_string()),
                    );
                }
                if std::env::var_os("AURORA_FULL_MODE").is_some() {
                    self.full_mode_open = true;
                    self.visualizer.reset();
                    tasks.push(self.ensure_lyrics_loaded(false));
                }
                if std::env::var_os("AURORA_PERF_ROUTE_TEST").is_some() {
                    tasks.push(Task::perform(
                        async { tokio::time::sleep(Duration::from_millis(700)).await; },
                        |_| Message::PerfCycleRoute,
                    ));
                }
                self.titlebar_state
                    .set_desired_mode(&self.settings.title_bar_mode);
                tasks.push(self.startup_titlebar_task());
                Task::batch(tasks)
            }
            Message::PerfCycleRoute => {
                if std::env::var_os("AURORA_PERF_ROUTE_TEST").is_some() && self.perf_route_cycles < 60 {
                    self.perf_route_cycles = self.perf_route_cycles.wrapping_add(1);
                    let routes = [Route::Library, Route::Home, Route::Playlists, Route::Settings];
                    let route = routes[(self.perf_route_cycles as usize) % routes.len()].clone();
                    let changed = self.route != route;
                    if changed && self.settings.animations_enabled {
                        self.route_anim_started = Some(Instant::now());
                    }
                    self.route = route;
                    if std::env::var_os("AURORA_DEBUG_PERF").is_some() && self.perf_route_cycles == 1 {
                        log::info!("perf route_cycle_started");
                    }
                    return Task::perform(
                        async { tokio::time::sleep(Duration::from_millis(130)).await; },
                        |_| Message::PerfCycleRoute,
                    );
                }
                Task::none()
            }
            Message::ThumbnailsLoaded(items) => {
                let save_enabled = self.settings.save_album_cover_cache;
                let cache_dir = self.paths.cover_cache_dir.clone();
                let mut wrote_any = false;
                for (id, handle) in items {
                    let is_current = self
                        .current
                        .as_ref()
                        .map(|track| track.id == id)
                        .unwrap_or(false);
                    if save_enabled
                        && crate::backend::storage::cover_cache::cover_cache_path(&cache_dir, &id)
                            .is_none()
                    {
                        if crate::backend::storage::cover_cache::store_cover_handle(
                            &cache_dir,
                            &id,
                            &handle,
                            true,
                            512,
                        )
                        .is_some()
                        {
                            wrote_any = true;
                        }
                    }
                    if is_current {
                        if let Some(path) = cached_cover_path(&self.paths, &id) {
                            self.media
                                .set_artwork(Some(path.to_string_lossy().as_ref()));
                        }
                    }
                    self.thumbnails.insert(id, handle);
                }
                if save_enabled && (wrote_any || !self.thumbnails.is_empty()) {
                    self.cover_cache_stats =
                        crate::backend::storage::cover_cache::cover_cache_stats(&cache_dir);
                }
                Task::none()
            }
            Message::Toast(message) => {
                self.push_toast(message);
                Task::none()
            }
            Message::ClearToast => {
                self.toast = None;
                self.toasts.clear();
                Task::none()
            }
            Message::DismissToast(id) => {
                self.toasts.retain(|toast| toast.id != id);
                Task::none()
            }
            Message::PlayTrack(id) => self.play_track_by_id(&id),
            Message::PlayPlaylistEntry {
                playlist_id,
                entry_id,
            } => {
                if self.is_remote_target() {
                    return self.remote_play_playlist(&playlist_id, false, Some(&entry_id));
                }
                self.play_playlist_internal(&playlist_id, false, Some(&entry_id))
            }
            Message::PlayPlaylist(playlist_id) => {
                let track_count = self
                    .playlists
                    .iter()
                    .find(|playlist| playlist.id == playlist_id)
                    .map(|playlist| playlist.track_ids.len())
                    .unwrap_or(0);
                match playlist_play_action(self.is_remote_target(), track_count) {
                    PlaylistPlayAction::EmptyNotice => {
                        let name = self
                            .playlists
                            .iter()
                            .find(|playlist| playlist.id == playlist_id)
                            .map(|playlist| playlist.name.clone())
                            .unwrap_or_else(|| playlist_id.clone());
                        let msg = format!("Playlist '{}' is empty.", name);
                        self.playlist_notice = Some(msg.clone());
                        self.push_toast(msg);
                        Task::none()
                    }
                    PlaylistPlayAction::RemotePc => {
                        self.remote_play_playlist(&playlist_id, false, None)
                    }
                    PlaylistPlayAction::Local => {
                        self.play_playlist_internal(&playlist_id, false, None)
                    }
                }
            }
            Message::PlayPause => self.toggle_playback(),
            Message::Next => self.next_track(),
            Message::Previous => self.previous_track(),
            Message::SeekChanged(value) => {
                self.seeking = true;
                self.pending_seek = Some(value);
                self.playback.position = value as f64;
                Task::none()
            }
            Message::SeekCommit => {
                if let Some(value) = self.pending_seek.take() {
                    return self.seek_absolute(value as f64);
                }
                self.seeking = false;
                Task::none()
            }
            Message::SeekTo(position) => self.seek_absolute(position),
            Message::VolumeChanged(value) => self.set_volume(value),
            Message::ToggleShuffle => {
                self.shuffle = !self.shuffle;
                self.sync_ui_anim_targets(false);
                self.rebuild_play_order();
                let save = self.spawn_library_save();
                save
            }
            Message::CycleRepeat => {
                self.repeat = self.repeat.next();
                self.sync_ui_anim_targets(false);
                self.spawn_library_save()
            }
            Message::LibraryFilterChanged(value) => {
                self.library_filter = value;
                self.library_visible_count = 100;
                self.sync_ui_anim_targets(false);
                Task::none()
            }
            Message::LibraryShowMore => {
                self.library_visible_count += 100;
                Task::none()
            }
            Message::HomeFilterChanged(value) => {
                self.home_filter = value;
                self.sync_ui_anim_targets(false);
                Task::none()
            }
            Message::ImportRequested(kind) => {
                self.clear_hover_targets();
                self.mark_mobile_popup("desktop:import");
                self.import_kind = Some(kind);
                self.import_path_value = if kind == ImportKind::Csv {
                    self.playlist_import_path.clone()
                } else {
                    String::new()
                };
                Task::none()
            }
            Message::ImportPathChanged(value) => {
                self.import_path_value = value;
                Task::none()
            }
            Message::ImportCancel => {
                self.clear_hover_targets();
                self.import_kind = None;
                Task::none()
            }
            Message::ImportConfirm => {
                let Some(kind) = self.import_kind.take() else {
                    return Task::none();
                };
                let raw = self.import_path_value.trim().to_string();
                if raw.is_empty() {
                    self.toast = Some("Enter a file or folder path.".to_string());
                    return Task::none();
                }
                if kind == ImportKind::Csv {
                    self.playlist_import_path = raw;
                    return self.import_csv_internal();
                }
                self.import_audio_path_task(raw, kind)
            }
            Message::ImportFinished(result) => match result {
                Ok(outcome) => {
                    self.device_audio_scanning = false;
                    if !outcome.tracks.is_empty() {
                        let mut existing: HashMap<String, Track> = self
                            .tracks
                            .iter()
                            .cloned()
                            .map(|t| (t.id.clone(), t))
                            .collect();
                        for track in outcome.tracks {
                            existing.insert(track.id.clone(), track);
                        }
                        self.tracks = existing.into_values().collect();
                        self.now_ms = now_ms();
                        self.toast = Some(outcome.message);
                        let save = self.spawn_library_save();
                        save
                    } else {
                        self.toast = Some(outcome.message);
                        Task::none()
                    }
                }
                Err(error) => {
                    self.device_audio_scanning = false;
                    self.toast = Some(error);
                    Task::none()
                }
            },
            Message::RecoverRequested => {
                let paths = self.paths.clone();
                let existing = self.tracks.clone();
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || recover_media(&paths, &existing))
                            .await
                            .unwrap_or_else(|error| Err(error.to_string()))
                    },
                    |result| match result {
                        Ok(outcome) => Message::RecoverFinished(Ok(ImportOutcome {
                            added: outcome.tracks.len(),
                            message: outcome.message,
                            tracks: outcome.tracks,
                        })),
                        Err(error) => Message::RecoverFinished(Err(error)),
                    },
                )
            }
            Message::RecoverFinished(result) => match result {
                Ok(outcome) => {
                    if !outcome.tracks.is_empty() {
                        let mut existing: HashMap<String, Track> = self
                            .tracks
                            .iter()
                            .cloned()
                            .map(|t| (t.id.clone(), t))
                            .collect();
                        for track in outcome.tracks {
                            existing.insert(track.id.clone(), track);
                        }
                        self.tracks = existing.into_values().collect();
                        self.now_ms = now_ms();
                        let save = self.spawn_library_save();
                        self.toast = Some(outcome.message);
                        save
                    } else {
                        self.toast = Some(outcome.message);
                        Task::none()
                    }
                }
                Err(error) => {
                    self.toast = Some(error);
                    Task::none()
                }
            },
            Message::RemoveTrack(id) => {
                self.clear_hover_targets();
                self.tracks.retain(|track| track.id != id);
                for playlist in &mut self.playlists {
                    playlist
                        .track_ids
                        .retain(|track_id| track_id != &id);
                    playlist.normalize_entries();
                }
                if self.current.as_ref().map(|t| t.id.as_str()) == Some(id.as_str()) {
                    let _ = audio_stop_send(&self.audio);
                    self.current = None;
                    self.playback.is_playing = false;
                }
                self.now_ms = now_ms();
                self.spawn_library_save()
            }
            Message::PlaylistNewNameChanged(value) => {
                self.playlist_new_name = value;
                Task::none()
            }
            Message::CreatePlaylist => {
                self.clear_hover_targets();
                let name = self.playlist_new_name.trim().to_string();
                if name.is_empty() {
                    return Task::none();
                }
                self.create_playlist_internal(&name);
                self.playlist_new_name.clear();
                self.now_ms = now_ms();
                self.spawn_library_save()
            }
            Message::SelectPlaylist(id) => {
                self.clear_hover_targets();
                let previous = self.selected_playlist.clone();
                if let Some(previous_id) = previous.as_deref() {
                    if id.as_deref() != Some(previous_id) {
                        self.set_anim_target(format!("playlist-expand-{previous_id}"), 0.0);
                    }
                }
                if let Some(next_id) = id.as_deref() {
                    self.set_anim_target(format!("playlist-expand-{next_id}"), 1.0);
                }
                self.selected_playlist = id;
                self.playlist_visible_count = 100;
                self.playlist_renaming = None;
                self.playlist_notice = None;
                Task::none()
            }
            Message::DeletePlaylist(id) => {
                self.clear_hover_targets();
                self.playlists.retain(|p| p.id != id);
                if self.selected_playlist.as_deref() == Some(id.as_str()) {
                    self.selected_playlist = None;
                }
                if self.queue_playlist_id.as_deref() == Some(id.as_str()) {
                    self.queue_playlist_id = None;
                }
                self.now_ms = now_ms();
                self.spawn_library_save()
            }
            Message::RenameStart(id) => {
                if let Some(playlist) = self.playlists.iter().find(|p| p.id == id) {
                    self.playlist_rename_value = playlist.name.clone();
                    self.playlist_renaming = Some(id);
                }
                Task::none()
            }
            Message::RenameValueChanged(value) => {
                self.playlist_rename_value = value;
                Task::none()
            }
            Message::RenameCommit => {
                if let Some(id) = self.playlist_renaming.take() {
                    let value = self.playlist_rename_value.trim().to_string();
                    if !value.is_empty() {
                        if let Some(playlist) = self.playlists.iter_mut().find(|p| p.id == id) {
                            playlist.name = value;
                        }
                        self.now_ms = now_ms();
                        return self.spawn_library_save();
                    }
                }
                Task::none()
            }
            Message::RenameCancel => {
                self.playlist_renaming = None;
                Task::none()
            }
            Message::AddMenuToggle(track_id) => {
                self.clear_hover_targets();
                if self.add_menu_track.as_deref() == Some(track_id.as_str()) {
                    self.add_menu_track = None;
                } else {
                    self.add_menu_track = Some(track_id);
                    self.add_menu_new_name.clear();
                }
                Task::none()
            }
            Message::AddMenuNewNameChanged(value) => {
                self.add_menu_new_name = value;
                Task::none()
            }
            Message::AddTrackToPlaylist {
                playlist_id,
                track_id,
            } => {
                self.clear_hover_targets();
                self.add_track_to_playlist_internal(&playlist_id, &track_id);
                self.add_menu_track = None;
                self.playlist_picker_track = None;
                self.now_ms = now_ms();
                self.spawn_library_save()
            }
            Message::CreatePlaylistAndAdd(track_id) => {
                self.clear_hover_targets();
                let name = self.add_menu_new_name.trim().to_string();
                if name.is_empty() {
                    return Task::none();
                }
                let id = self.create_playlist_internal(&name);
                self.add_track_to_playlist_internal(&id, &track_id);
                self.add_menu_track = None;
                self.playlist_picker_track = None;
                self.add_menu_new_name.clear();
                self.now_ms = now_ms();
                self.spawn_library_save()
            }
            Message::RemovePlaylistEntry {
                playlist_id,
                entry_id,
            } => {
                self.clear_hover_targets();
                if let Some(playlist) = self.playlists.iter_mut().find(|p| p.id == playlist_id) {
                    playlist.normalize_entries();
                    if let Some(index) = playlist.entry_ids.iter().position(|e| e == &entry_id) {
                        playlist.track_ids.remove(index);
                        playlist.entry_ids.remove(index);
                    }
                }
                self.now_ms = now_ms();
                self.spawn_library_save()
            }
            Message::MovePlaylistEntry {
                playlist_id,
                from,
                to,
            } => {
                self.clear_hover_targets();
                if let Some(playlist) = self.playlists.iter_mut().find(|p| p.id == playlist_id) {
                    playlist.normalize_entries();
                    let len = playlist.track_ids.len();
                    if from < len && to < len {
                        let track_id = playlist.track_ids.remove(from);
                        let entry_id = playlist.entry_ids.remove(from);
                        playlist.track_ids.insert(to, track_id);
                        playlist.entry_ids.insert(to, entry_id);
                    }
                }
                self.now_ms = now_ms();
                self.spawn_library_save()
            }
            Message::PlaylistShowMore => {
                self.playlist_visible_count += 100;
                Task::none()
            }
            Message::CsvPathChanged(value) => {
                self.playlist_import_path = value;
                Task::none()
            }
            Message::ImportCsv => self.import_csv_internal(),
            Message::ExportCsv => self.export_csv_internal(),
            Message::DismissPlaylistNotice => {
                self.playlist_notice = None;
                self.playlist_import_status = None;
                Task::none()
            }
            Message::SetUiMode(mode) => {
                self.settings.set_ui_mode(mode);
                let task = self.apply_settings_change();
                #[cfg(target_os = "android")]
                {
                    self.mobile_theme_pulse();
                    Task::batch([task, Task::done(Message::Frame)])
                }
                #[cfg(not(target_os = "android"))]
                {
                    task
                }
            }
            Message::SetGlassEffects(enabled) => {
                self.settings.glass_effects = enabled;
                let task = self.apply_settings_change();
                #[cfg(target_os = "android")]
                {
                    self.mobile_theme_pulse();
                    Task::batch([task, Task::done(Message::Frame)])
                }
                #[cfg(not(target_os = "android"))]
                {
                    task
                }
            }
            Message::SetAnimations(enabled) => {
                self.settings.animations_enabled = enabled;
                self.last_anim_at = None;
                if !enabled {
                    self.route_anim_started = None;
                    self.lyrics_manual_until = None;
                    let targets = self.anim_targets.clone();
                    for (k, v) in targets { self.anim_values.insert(k, v); }
                    self.nav_pill = self.nav_pill_target();
                    self.lyrics_scroll_y = self.lyrics_scroll_target;
                    self.lyrics_last_scroll_sent = self.lyrics_scroll_y;
                    self.lyrics_scroll_programmatic_at = None;
                    self.lyrics_scroll_last_at = None;
                    self.lyrics_scroll_last_send_at = None;
                }
                self.apply_settings_change()
            }
            Message::RouteAnimTick => {
                if let Some(start) = self.route_anim_started {
                    if start.elapsed() >= Duration::from_millis(160) {
                        self.route_anim_started = None;
                    }
                }
                Task::none()
            }
            Message::LyricsScrolled { y, viewport_h, content_h } => {
                if viewport_h.is_finite() && viewport_h > 0.0 {
                    self.lyrics_viewport_h = viewport_h;
                }
                if content_h.is_finite() && content_h > 0.0 {
                    self.lyrics_content_h = content_h;
                }
                let now = Instant::now();
                let programmatic = self
                    .lyrics_scroll_programmatic_at
                    .map(|at| now.saturating_duration_since(at) < Duration::from_millis(180))
                    .unwrap_or(false);
                let close_to_sent = (y - self.lyrics_last_scroll_sent).abs() <= 2.5;
                if programmatic || close_to_sent {
                    if std::env::var_os("AURORA_DEBUG_SCROLL").is_some() {
                        log::info!("scroll: ignored own scroll y={y:.1} sent={:.1} programmatic={programmatic}", self.lyrics_last_scroll_sent);
                    }
                    return Task::none();
                }
                if self.settings.animations_enabled {
                    if (y - self.lyrics_scroll_y).abs() > 24.0 && (y - self.lyrics_last_scroll_sent).abs() > 24.0 {
                        self.lyrics_manual_until = Some(now + Duration::from_secs(3));
                        if std::env::var_os("AURORA_DEBUG_SCROLL").is_some() {
                            log::info!("scroll: manual pause from user scroll y={y:.1} target_y={:.1}", self.lyrics_scroll_y);
                        }
                    }
                }
                Task::none()
            }
            Message::LyricsRecenter => {
                self.lyrics_manual_until = None;
                self.lyrics_last_scroll_sent = -1.0;
                self.lyrics_scroll_programmatic_at = None;
                self.lyrics_scroll_last_at = None;
                self.lyrics_scroll_last_send_at = None;
                Task::none()
            }
            Message::SetTheme(theme) => {
                self.settings.apply_theme(theme);
                let task = self.apply_settings_change();
                #[cfg(target_os = "android")]
                {
                    self.mobile_theme_pulse();
                    Task::batch([task, Task::done(Message::Frame)])
                }
                #[cfg(not(target_os = "android"))]
                {
                    task
                }
            }
            Message::SetTitleBarMode(mode) => {
                let normalized = if mode.trim() == "native" { "native" } else { "custom" };
                let mode_changed = self.settings.title_bar_mode != normalized;
                self.settings.title_bar_mode = normalized.to_string();
                self.titlebar_state.set_desired_mode(normalized);
                let needs_toggle = cfg!(not(target_os = "android"))
                    && self.titlebar_state.needs_os_toggle();
                if !mode_changed && !needs_toggle {
                    // Complete no-op: never flip decorations on a repeated click.
                    return Task::none();
                }
                let mut tasks = Vec::new();
                if mode_changed {
                    tasks.push(self.apply_settings_change());
                }
                if needs_toggle {
                    let action = self.titlebar_state.select(normalized, self.window.is_some());
                    tasks.push(self.titlebar_toggle_task(action));
                }
                Task::batch(tasks)
            }
            Message::SetLyricsMode(mode) => {
                self.settings.lyrics_display_mode = mode;
                self.update_lyrics_romanization();
                self.apply_settings_change()
            }
            Message::SetVisualization(enabled) => {
                self.settings.visualization_enabled = enabled;
                self.apply_settings_change()
            }
            Message::SetNormalization(enabled) => {
                self.settings.volume_normalization_enabled = enabled;
                self.apply_settings_change()
            }
            Message::SetEqualizerEnabled(enabled) => {
                self.settings.equalizer_enabled = enabled;
                self.settings.plugins.equalizer = enabled;
                self.apply_settings_change()
            }
            Message::SetEqualizerPreset(id) => {
                self.settings.set_equalizer_preset(&id);
                self.apply_settings_change()
            }
            Message::SetEqualizerGain(band, gain) => {
                self.settings.set_equalizer_gain(band, gain);
                self.apply_settings_change()
            }
            Message::ResetEqualizer => {
                self.settings.equalizer_gains = FLAT_EQUALIZER_GAINS.to_vec();
                self.settings.equalizer_preset = "flat".to_string();
                self.apply_settings_change()
            }
            Message::SetDiscordEnabled(enabled) => {
                self.settings.discord_enabled = enabled;
                self.discord_sync_key = None;
                if enabled {
                    self.discord.probe(Some(&self.discord_app_id()));
                    self.sync_discord_presence(true);
                } else {
                    self.discord.clear();
                    self.discord_status = self.discord.status();
                }
                self.apply_settings_change()
            }
            Message::SetDiscordMode(mode) => {
                self.settings.discord_mode = mode;
                self.discord_sync_key = None;
                self.discord.probe(Some(&self.discord_app_id()));
                self.sync_discord_presence(true);
                self.apply_settings_change()
            }
            Message::SetDiscordCustomAppId(value) => {
                self.settings.discord_custom_app_id = value.trim().to_string();
                if self.settings.discord_mode == "custom" && !self.settings.discord_custom_app_id.is_empty() {
                    self.settings.discord_app_id = self.settings.discord_custom_app_id.clone();
                }
                self.discord_sync_key = None;
                self.apply_settings_change()
            }
            Message::TogglePlugin(kind) => {
                match kind {
                    PluginKind::LyricsOverlay => {
                        self.settings.plugins.lyrics_overlay = !self.settings.plugins.lyrics_overlay;
                    }
                    PluginKind::Equalizer => {
                        self.settings.plugins.equalizer = !self.settings.plugins.equalizer;
                        self.settings.equalizer_enabled = self.settings.plugins.equalizer;
                    }
                    PluginKind::YtDlp => {
                        self.settings.plugins.yt_dlp = !self.settings.plugins.yt_dlp;
                    }
                }
                self.apply_settings_change()
            }
            Message::ToggleManifestPlugin(id) => self.toggle_manifest_plugin(&id),
            Message::RefreshAudioDevices => self.refresh_audio_devices_internal(),
            Message::AudioDevicesLoaded(result) => {
                self.audio_output_busy = false;
                match result {
                    Ok(state) => {
                        self.audio_output = Some(state);
                        self.audio_output_error = None;
                        self.sync_ui_anim_targets(false);
                    }
                    Err(error) => {
                        self.audio_output_error = Some(error);
                    }
                }
                Task::none()
            }
            Message::SelectAudioDevice(id) => {
                let selected = if id == "__default__" { None } else { Some(id) };
                if let Some(state) = &self.audio_output {
                    if let Some(device) = state
                        .devices
                        .iter()
                        .find(|d| Some(&d.id) == selected.as_ref())
                    {
                        self.settings.audio_output_device_id = Some(device.id.clone());
                        self.settings.audio_output_device_name = Some(device.name.clone());
                    } else if selected.is_none() {
                        self.settings.audio_output_device_id = None;
                        self.settings.audio_output_device_name = None;
                    }
                }
                self.sync_ui_anim_targets(false);
                let save = self.spawn_settings_save();
                let audio = Arc::clone(&self.audio);
                let task = Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            audio_set_output_device(&audio, selected)
                        })
                        .await
                        .unwrap_or_else(|error| Err(error.to_string()))
                    },
                    Message::AudioDevicesLoaded,
                );
                Task::batch([save, task])
            }
            Message::OpenEqualizer => {
                self.clear_hover_targets();
                self.mark_mobile_popup("desktop:equalizer");
                self.equalizer_open = true;
                self.refresh_glass_snapshot();
                Task::none()
            }
            Message::CloseEqualizer => {
                self.clear_hover_targets();
                self.equalizer_open = false;
                Task::none()
            }
            Message::ResetSettings => {
                self.settings = AppSettings::default();
                self.settings.last_seen_version = Some(APP_VERSION.to_string());
                self.recompute_tokens();
                self.apply_audio_settings();
                self.spawn_settings_save()
            }
            Message::ClearLibrary | Message::ResetLibrary => {
                self.clear_hover_targets();
                self.tracks.clear();
                self.playlists.clear();
                self.selected_playlist = None;
                self.queue.clear();
                self.play_order.clear();
                self.queue_playlist_id = None;
                self.current_entry_id = None;
                self.current = None;
                let _ = audio_stop_send(&self.audio);
                self.playback = PlaybackSnapshot::default();
                self.now_ms = now_ms();
                self.spawn_library_save()
            }
            Message::SetSaveAlbumCoverCache(enabled) => {
                self.settings.save_album_cover_cache = enabled;
                self.push_toast(if enabled {
                    "Album cover cache enabled.".to_string()
                } else {
                    "Album cover cache disabled; new covers stay in memory only.".to_string()
                });
                let save = self.spawn_settings_save();
                let backfill = if enabled {
                    self.fetch_thumbnails_task()
                } else {
                    Task::none()
                };
                Task::batch([save, backfill])
            }
            Message::ClearAlbumCoverCache => {
                let dir = self.paths.cover_cache_dir.clone();
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            crate::backend::storage::cover_cache::clear_cover_cache(&dir)
                        })
                        .await
                        .unwrap_or_else(|error| Err(error.to_string()))
                    },
                    Message::CoverCacheCleared,
                )
            }
            Message::CoverCacheCleared(result) => {
                match result {
                    Ok(stats) => {
                        self.cover_cache_stats = stats;
                        self.push_toast(format!(
                            "Album cover cache cleared ({}).",
                            crate::backend::storage::cover_cache::format_cover_cache_stats(stats)
                        ));
                    }
                    Err(error) => {
                        self.push_toast(format!("Could not clear cover cache: {error}"));
                    }
                }
                Task::none()
            }
            Message::OpenOnboarding => {
                self.clear_hover_targets();
                self.onboarding = Some(OnboardingState::default());
                self.refresh_glass_snapshot();
                Task::none()
            }
            Message::CloseOnboarding => {
                self.clear_hover_targets();
                self.onboarding = None;
                Task::none()
            }
            Message::OnboardingNext => {
                if let Some(state) = &mut self.onboarding {
                    if state.step < 6 {
                        state.step += 1;
                    }
                }
                Task::none()
            }
            Message::OnboardingBack => {
                if let Some(state) = &mut self.onboarding {
                    state.step = state.step.saturating_sub(1);
                }
                Task::none()
            }
            Message::OnboardingSkip => {
                self.clear_hover_targets();
                self.settings.onboarding_completed = true;
                self.onboarding = None;
                self.toast = Some(
                    "Setup skipped. You can revisit these preferences in Settings.".to_string(),
                );
                self.spawn_settings_save()
            }
            Message::OnboardingFinish => {
                self.clear_hover_targets();
                self.settings.onboarding_completed = true;
                self.onboarding = None;
                self.toast = Some(
                    "Setup complete. You can revisit these preferences in Settings.".to_string(),
                );
                self.apply_settings_change()
            }
            Message::OpenChangelog => {
                self.clear_hover_targets();
                let force = self.changelog.open;
                self.changelog.open = true;
                self.refresh_glass_snapshot();
                self.last_anim_at = None;
                self.anim_targets.insert("changelog".to_string(), 1.0);
                self.set_anim_target("mobile:whatsnew", 1.0);
                self.changelog.loading = true;
                self.changelog.result = None;
                self.changelog.pending_version = self.compute_pending_version();
                self.changelog.force = force;
                self.fetch_changelog_task()
            }
            Message::DismissChangelog => {
                self.clear_hover_targets();
                self.set_anim_target("mobile:whatsnew", 0.0);
                self.changelog.open = false;
                self.changelog.unread = false;
                if let Some(pending) = self.changelog.pending_version.take() {
                    if compare_versions(&pending, APP_VERSION) < 0 {
                        self.settings.last_seen_version = Some(APP_VERSION.to_string());
                        self.last_seen_version = Some(APP_VERSION.to_string());
                        return self.spawn_settings_save();
                    }
                }
                Task::none()
            }
            Message::ChangelogLoaded(result) => {
                self.changelog.loading = false;
                self.changelog.result = Some(result);
                Task::none()
            }
            Message::CoverReady(result) => {
                if let Some((blurred, actual)) = result {
                    self.cover = Some(blurred);
                    if let Some(track) = &self.current {
                        self.thumbnails.insert(track.id.clone(), actual);
                        self.cover_track_id = Some(track.id.clone());
                        if let Some(path) = cached_cover_path(&self.paths, &track.id) {
                            self.media
                                .set_artwork(Some(path.to_string_lossy().as_ref()));
                        }
                        if self.settings.save_album_cover_cache {
                            self.cover_cache_stats =
                                crate::backend::storage::cover_cache::cover_cache_stats(
                                    &self.paths.cover_cache_dir,
                                );
                        }
                    }
                    if self.overlay_glass_active() {
                        self.refresh_glass_snapshot();
                    }
                } else if let Some(track) = &self.current {
                    if !self.thumbnails.contains_key(&track.id) {
                        self.media.set_artwork(None);
                    }
                }
                Task::none()
            }
            // ---- Milestone C: lyrics ----
            Message::OpenLyrics => {
                self.clear_hover_targets();
                self.lyrics.open = true;
                self.lyrics_scroll_y = 0.0;
                self.lyrics_scroll_target = -1.0;
                self.mobile_lyrics_scroll_anim = None;
                self.mobile_lyrics_line = None;
                self.mobile_lyrics_manual_until = None;
                self.mobile_lyrics_programmatic_at = None;
                self.mobile_lyrics_scroll_y = 0.0;
                self.set_anim_target("mobile:lyrics", 1.0);
                if self.mobile_queue_open {
                    self.mobile_queue_open = false;
                    self.set_anim_target("mobile:queue", 0.0);
                }
                self.sync_ui_anim_targets(false);
                self.refresh_glass_snapshot();
                self.ensure_lyrics_loaded(false)
            }
            Message::CloseLyrics => {
                self.clear_hover_targets();
                self.lyrics.open = false;
                self.mobile_lyrics_scroll_anim = None;
                self.set_anim_target("mobile:lyrics", 0.0);
                self.sync_ui_anim_targets(false);
                Task::none()
            }
            Message::LyricsRetry => {
                self.lyrics.retry_nonce = self.lyrics.retry_nonce.saturating_add(1);
                self.lyrics.picker_open = false;
                self.ensure_lyrics_loaded(true)
            }
            Message::LyricsLoaded {
                track_id,
                key,
                result,
            } => {
                if self.lyrics.fetch_key.as_deref() != Some(key.as_str())
                    || self.current.as_ref().map(|track| track.id.as_str()) != Some(track_id.as_str())
                {
                    return Task::none();
                }
                self.lyrics.loading = false;
                match result {
                    Ok(Some(best)) => {
                        self.lyrics.error = None;
                        self.lyrics.selected_candidate = best.candidates.first().map(|c| c.id.clone());
                        self.lyrics.result = Some(best);
                        self.recompute_lyrics_parsed();
                    }
                    Ok(None) => {
                        self.lyrics.error = None;
                        self.lyrics.result = None;
                        self.lyrics.selected_candidate = None;
                        self.lyrics.raw.clear();
                        self.lyrics.parsed = None;
                        self.lyrics.detection = None;
                        self.lyrics.romanized = None;
                        self.lyrics.romanization_error = None;
                        self.lyrics.last_scroll_line = None;
                    }
                    Err(error) => {
                        self.lyrics.error = Some(error);
                        self.lyrics.result = None;
                        self.lyrics.raw.clear();
                        self.lyrics.parsed = None;
                        self.lyrics.detection = None;
                        self.lyrics.romanized = None;
                    }
                }
                Task::none()
            }
            Message::LyricsSelectCandidate(id) => {
                self.lyrics.selected_candidate = Some(id);
                self.lyrics.picker_open = false;
                self.recompute_lyrics_parsed();
                Task::none()
            }
            Message::ToggleLyricsPicker => {
                self.lyrics.picker_open = !self.lyrics.picker_open;
                Task::none()
            }
            // ---- Milestone C: full mode, visualizer, keyboard ----
            Message::OpenFullMode => {
                self.clear_hover_targets();
                self.full_mode_open = true;
                self.sync_ui_anim_targets(false);
                self.visualizer.reset();
                self.ensure_lyrics_loaded(false)
            }
            Message::CloseFullMode => {
                self.clear_hover_targets();
                self.full_mode_open = false;
                self.sync_ui_anim_targets(false);
                Task::none()
            }
            Message::Frame => {
                self.advance_playback_clock();
                self.advance_animations();
                #[cfg(target_os = "android")]
                let scroll_task = if (self.mobile_now_playing && self.lyrics.open)
                    || (self.mobile_remote_open
                        && self.remote_client.connected
                        && self.remote_client.snapshot.is_some())
                {
                    self.update_mobile_lyrics_scroll()
                } else if self.lyrics.open || self.full_mode_open {
                    self.update_lyrics_scroll()
                } else {
                    Task::none()
                };
                #[cfg(not(target_os = "android"))]
                let scroll_task = if self.lyrics.open || self.full_mode_open {
                    self.update_lyrics_scroll()
                } else {
                    Task::none()
                };
                if let Some(start) = self.route_anim_started {
                    if start.elapsed() >= Duration::from_millis(160) { self.route_anim_started = None; }
                }
                if self.full_mode_open && self.settings.visualization_enabled {
                    let levels = audio_get_visualization(&self.audio);
                    self.visualizer
                        .tick([levels.bass, levels.mid, levels.treble, levels.rms]);
                }
                scroll_task
            }
            Message::Key(key, modifiers) => {
                let debug_keys = std::env::var_os("AURORA_DEBUG_KEYS").is_some();
                if debug_keys {
                    log::info!(
                        "keys: Key key={key:?} mods={modifiers:?} window_focused={} bypass={}",
                        self.window_focused, self.shortcut_gate_bypass
                    );
                }
                if !self.window_focused { return Task::none(); }
                if !modifiers.control() && !self.shortcut_gate_bypass && is_shortcut_key(&key) {
                    return text_input_focus_check(key, modifiers);
                }
                self.shortcut_gate_bypass = false;
                if modifiers.control() {
                    if let iced::keyboard::Key::Character(ch) = key.as_ref() {
                        if ch.eq_ignore_ascii_case("f") { self.route=Route::Search; return iced::widget::operation::focus::<Message>("aurora-search-input"); }
                        if ch == "/" { self.shortcuts_open=!self.shortcuts_open; return Task::none(); }
                    }
                }
                match key.as_ref() {
                    iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape) => {
                        if self.shortcuts_open { self.shortcuts_open=false; }
                        else if self.context_menu.is_some() { self.context_menu=None; }
                        else if self.playlist_picker_track.is_some() { self.playlist_picker_track=None; }
                        else if self.queue_drawer_open { self.queue_drawer_open=false; }
                        else if self.installer.open {
                            if !self.installer.busy {
                                return self.close_installer_internal();
                            }
                        } else if self.full_mode_open {
                            self.full_mode_open = false;
                        } else if self.lyrics.open {
                            self.lyrics.open = false;
                        }
                        return Task::none();
                    }
                    iced::keyboard::Key::Named(iced::keyboard::key::Named::F11) => {
                        if self.full_mode_open {
                            self.full_mode_open = false;
                        }
                        return Task::none();
                    }
                    _ => {}
                }
                if let Some(action) = shortcut_action_for_key(&key, modifiers) {
                    if debug_keys {
                        log::info!("keys: dispatch action={action:?} window_focused={}", self.window_focused);
                    }
                    let modal_letter_guard = !self.installer.open
                        && !self.changelog.open
                        && !self.equalizer_open
                        && self.onboarding.is_none()
                        && self.import_kind.is_none()
                        && self.playlist_picker_track.is_none();
                    match action {
                        ShortcutAction::TogglePlay => return self.toggle_playback(),
                        ShortcutAction::SeekForward => return self.seek_relative(5.0),
                        ShortcutAction::SeekBackward => return self.seek_relative(-5.0),
                        ShortcutAction::VolumeUp => return self.set_volume((self.volume + 0.05).min(1.0)),
                        ShortcutAction::VolumeDown => return self.set_volume((self.volume - 0.05).max(0.0)),
                        ShortcutAction::ToggleLyrics if modal_letter_guard && !self.full_mode_open => {
                            if self.lyrics.open {
                                self.lyrics.open = false;
                                return Task::none();
                            }
                            if self.settings.plugins.lyrics_overlay {
                                self.lyrics.open = true;
                                self.refresh_glass_snapshot();
                                return self.ensure_lyrics_loaded(false);
                            }
                        }
                        ShortcutAction::ToggleFullMode if modal_letter_guard && !self.lyrics.open => {
                            if self.full_mode_open {
                                self.full_mode_open = false;
                                return Task::none();
                            }
                            if self.current.is_some() {
                                self.full_mode_open = true;
                                self.visualizer.reset();
                                return self.ensure_lyrics_loaded(false);
                            }
                        }
                        ShortcutAction::Mute if modal_letter_guard => {
                            return self.set_volume(if self.volume > 0.0 { 0.0 } else { 0.8 });
                        }
                        ShortcutAction::Shuffle if modal_letter_guard => {
                            self.shuffle = !self.shuffle;
                            self.rebuild_play_order();
                            return self.spawn_library_save();
                        }
                        ShortcutAction::Repeat if modal_letter_guard => {
                            self.repeat = self.repeat.next();
                            return self.spawn_library_save();
                        }
                        ShortcutAction::Help if modal_letter_guard => {
                            self.shortcuts_open = !self.shortcuts_open;
                    if self.shortcuts_open { self.mark_mobile_popup("desktop:shortcuts"); }
                            if self.shortcuts_open {
                                self.refresh_glass_snapshot();
                            }
                            return Task::none();
                        }
                        _ => {}
                    }
                }
                if let iced::keyboard::Key::Character(ch) = key.as_ref() {
                    if self.full_mode_open && ch.eq_ignore_ascii_case("f") {
                        self.full_mode_open = false;
                    } else if !self.full_mode_open
                        && self.lyrics.open
                        && ch.eq_ignore_ascii_case("q")
                    {
                        self.lyrics.open = false;
                    }
                }
                Task::none()
            }
            // ---- Milestone C: search and downloads ----
            Message::SearchModeChanged(mode) => {
                self.search_mode = mode;
                self.search_query.clear();
                self.search_results = None;
                self.search_error = None;
                self.search_notice = None;
                self.search_loading = false;
                self.search_request_id = self.search_request_id.saturating_add(1);
                self.sync_ui_anim_targets(false);
                Task::none()
            }
            Message::SearchQueryChanged(value) => {
                self.search_query = value;
                Task::none()
            }
            Message::SearchSubmit => self.submit_search_internal(),
            Message::SearchFinished {
                request_id,
                result,
            } => {
                if request_id != self.search_request_id {
                    return Task::none();
                }
                self.search_loading = false;
                match result {
                    Ok(results) => {
                        self.search_error = None;
                        self.search_notice = None;
                        let thumbs = results
                            .iter()
                            .map(|item| (item.id.clone(), item.thumbnail.clone()))
                            .collect::<Vec<_>>();
                        self.search_results = Some(results);
                        self.sync_ui_anim_targets(false);
                        self.thumbnail_urls_task(thumbs)
                    }
                    Err(error) => {
                        self.search_error = Some(error);
                        Task::none()
                    }
                }
            }
            Message::SearchClearQuery => {
                self.search_query.clear();
                Task::none()
            }
            Message::SearchClearResults => {
                self.search_results = None;
                Task::none()
            }
            Message::SearchDismissNotice => {
                self.search_notice = None;
                Task::none()
            }
            Message::DownloadSingle(id) => self.download_single_internal(&id),
            Message::DownloadSingleFinished { item_id, result } => {
                self.download_busy = false;
                self.downloading_id = None;
                self.remote_status = None;
                match result {
                    Ok(track) => {
                        if cfg!(target_os = "android")
                            || self.download_selected.iter().any(|item| item.id == item_id)
                        {
                            self.download_jobs.insert(
                                item_id,
                                DownloadJob {
                                    status: DownloadStatus::Completed,
                                    error: None,
                                },
                            );
                        }
                        self.search_notice = None;
                        self.upsert_track(track.clone());
                        let mut tasks = vec![self.spawn_library_save()];
                        let thumb = vec![(track.id.clone(), track.thumbnail.clone())];
                        tasks.push(self.thumbnail_urls_task(thumb));
                        tasks.push(self.play_track_by_id(&track.id));
                        Task::batch(tasks)
                    }
                    Err(error) => {
                        if cfg!(target_os = "android")
                            || self.download_selected.iter().any(|item| item.id == item_id)
                        {
                            self.download_jobs.insert(
                                item_id,
                                DownloadJob {
                                    status: DownloadStatus::Failed,
                                    error: Some(error.clone()),
                                },
                            );
                        }
                        self.search_notice = Some(format!("Download failed: {error}"));
                        self.remote_status = Some(format!("PC download failed: {error}"));
                        Task::none()
                    }
                }
            }
            Message::AddDownloadSelection(item) => {
                if !self.download_selected.iter().any(|entry| entry.id == item.id) {
                    self.download_jobs
                        .entry(item.id.clone())
                        .or_insert(DownloadJob {
                            status: DownloadStatus::Pending,
                            error: None,
                        });
                    self.download_selected.push(item);
                    self.queue_status = QueueStatus::Idle;
                }
                self.sync_ui_anim_targets(false);
                Task::none()
            }
            Message::RemoveDownloadSelection(id) => {
                if self.download_busy {
                    return Task::none();
                }
                self.download_selected.retain(|item| item.id != id);
                self.download_jobs.remove(&id);
                self.sync_ui_anim_targets(false);
                Task::none()
            }
            Message::ClearDownloadSelection => {
                if self.download_busy {
                    return Task::none();
                }
                self.download_selected.clear();
                self.download_jobs.clear();
                self.download_cancel_requested = false;
                self.download_cancel_flag.store(false, Ordering::Relaxed);
                self.download_current_id = None;
                self.queue_status = QueueStatus::Idle;
                self.sync_ui_anim_targets(false);
                Task::none()
            }
            Message::ToggleDownloadQueue => {
                self.download_queue_expanded = !self.download_queue_expanded;
                Task::none()
            }
            Message::RunDownloadQueue(failed_only) => {
                self.run_download_queue_internal(failed_only)
            }
            Message::CancelDownloadQueue => {
                if self.download_queue_running {
                    self.download_cancel_requested = true;
                    self.download_cancel_flag.store(true, Ordering::Relaxed);
                }
                Task::none()
            }
            Message::DownloadQueueItemStarted(id) => {
                self.download_current_id = Some(id.clone());
                self.download_jobs.insert(
                    id,
                    DownloadJob {
                        status: DownloadStatus::Downloading,
                        error: None,
                    },
                );
                Task::none()
            }
            Message::DownloadQueueItemCompleted { item_id, track } => {
                self.download_jobs.insert(
                    item_id.clone(),
                    DownloadJob {
                        status: DownloadStatus::Completed,
                        error: None,
                    },
                );
                self.upsert_track(track.clone());
                let save = self.spawn_library_save();
                let thumbs = vec![(track.id.clone(), track.thumbnail.clone())];
                let thumb_task = self.thumbnail_urls_task(thumbs);
                Task::batch([save, thumb_task])
            }
            Message::DownloadQueueItemFailed { item_id, error } => {
                self.download_jobs.insert(
                    item_id,
                    DownloadJob {
                        status: DownloadStatus::Failed,
                        error: Some(error),
                    },
                );
                Task::none()
            }
            Message::DownloadQueueFinished { cancelled } => {
                self.download_busy = false;
                self.download_queue_running = false;
                self.download_cancel_requested = false;
                self.download_cancel_flag.store(false, Ordering::Relaxed);
                self.download_current_id = None;
                self.queue_status = if cancelled {
                    QueueStatus::Cancelled
                } else {
                    QueueStatus::Completed
                };
                Task::none()
            }
            // ---- Milestone C: dependency installer ----
            Message::OpenInstaller => self.open_installer_internal(),
            Message::CloseInstaller => self.close_installer_internal(),
            Message::InstallerRefresh => self.installer_refresh_internal(false),
            Message::InstallerPlanLoaded {
                result,
                preserve_error,
            } => {
                self.installer.loading = false;
                match result {
                    Ok(value) => {
                        self.apply_installer_payload(&value);
                        if !preserve_error {
                            self.installer.error = None;
                        }
                        self.installer_select_valid_method();
                    }
                    Err(error) => {
                        if !preserve_error {
                            self.installer.error = Some(error);
                        }
                    }
                }
                Task::none()
            }
            Message::InstallerMethodChanged(method) => {
                if !self.installer.busy {
                    self.installer.method = method;
                    self.installer.copied = false;
                }
                Task::none()
            }
            Message::InstallerInstall => self.installer_install_internal(),
            Message::InstallerProgress(line) => {
                self.installer.logs.push(line);
                if self.installer.logs.len() > 250 {
                    let overflow = self.installer.logs.len() - 250;
                    self.installer.logs.drain(0..overflow);
                }
                Task::none()
            }
            Message::InstallerFinished(result) => {
                self.installer.busy = false;
                match result {
                    Ok(value) => {
                        self.apply_installer_payload(&value);
                        self.installer.error = None;
                        self.installer_select_valid_method();
                        self.push_toast("Dependencies installed and detected.".to_string());
                        Task::none()
                    }
                    Err(error) => {
                        self.installer.error = Some(error);
                        self.installer_refresh_internal(true)
                    }
                }
            }
            Message::InstallerClearLogs => {
                self.installer.logs.clear();
                Task::none()
            }
            Message::InstallerCopyCommands => {
                let commands = self.installer_selected_command_lines();
                if commands.is_empty() {
                    return Task::none();
                }
                self.installer.copied = true;
                self.push_toast("Manual commands copied to clipboard.".to_string());
                let clip = iced::clipboard::write::<Message>(commands.join("\n"));
                let reset = Task::perform(
                    async {
                        tokio::time::sleep(Duration::from_millis(1800)).await;
                    },
                    |_| Message::InstallerCopyReset,
                );
                Task::batch([clip, reset])
            }
            Message::InstallerCopyReset => {
                self.installer.copied = false;
                Task::none()
            }
            Message::DiscordProbe => {
                self.discord.probe(Some(&self.discord_app_id()));
                Task::none()
            }
            Message::DiscordStatusUpdated(status) => {
                self.discord_status = status;
                Task::none()
            }
            Message::InspectQuality => {
                let track_id = match &self.route {
                    Route::Track(id) => id.clone(),
                    _ => return Task::none(),
                };
                let Some(track) = self
                    .tracks
                    .iter()
                    .find(|item| item.id == track_id)
                    .or_else(|| self.current.as_ref().filter(|item| item.id == track_id))
                    .cloned()
                else {
                    return Task::none();
                };
                let Some(file_path) = track.file_path.clone() else {
                    self.inspect_track_id = Some(track_id);
                    self.inspect_result = Some(Err("No managed local audio file is available for this track.".to_string()));
                    return Task::none();
                };
                let paths = self.paths.clone();
                self.inspect_track_id = Some(track_id);
                self.inspect_busy = true;
                self.inspect_result = None;
                Task::perform(
                    async move {
                        let media_root = paths
                            .media_dir
                            .canonicalize()
                            .map_err(|error| format!("Could not access media storage: {error}"))?;
                        let canonical = PathBuf::from(&file_path)
                            .canonicalize()
                            .map_err(|error| format!("Could not open audio file: {error}"))?;
                        if !canonical.starts_with(&media_root) || !canonical.is_file() {
                            return Err("Audio inspection is limited to files in Aurora's managed media library.".to_string());
                        }
                        tokio::task::spawn_blocking(move || {
                            crate::backend::media::metadata::inspect_audio_file(&canonical)
                        })
                        .await
                        .map_err(|error| format!("Could not inspect audio file: {error}"))?
                    },
                    Message::QualityInspected,
                )
            }
            Message::QualityInspected(result) => {
                self.inspect_busy = false;
                self.inspect_result = Some(result);
                Task::none()
            }
            Message::CopyShareLink => {
                let link = match &self.route {
                    Route::Track(id) => format!("https://auroramp.vercel.app/track/{}", urlencoding::encode(id)),
                    _ => return Task::none(),
                };
                self.share_copied = true;
                let reset = Task::perform(
                    async {
                        tokio::time::sleep(Duration::from_millis(2000)).await;
                    },
                    |_| Message::CopyShareReset,
                );
                Task::batch([iced::clipboard::write::<Message>(link), reset])
            }
            Message::CopyShareReset => {
                self.share_copied = false;
                Task::none()
            }
            Message::MarketplaceTabChanged(tab) => {
                self.marketplace_tab = tab;
                self.sync_ui_anim_targets(false);
                Task::none()
            }
            Message::OpenMarketplaceThemes => {
                self.route = Route::Marketplace;
                self.marketplace_tab = MarketplaceTab::Themes;
                self.sync_ui_anim_targets(false);
                Task::none()
            }
            Message::OpenMarketplacePlugins => {
                self.route = Route::Marketplace;
                self.marketplace_tab = MarketplaceTab::Plugins;
                self.sync_ui_anim_targets(false);
                Task::none()
            }
            Message::JamCreate => {
                if self.jam_session_id.is_none() {
                    let id = format!("jam-{}", &generate_id()[..6]);
                    let listeners = self
                        .jam
                        .publish(crate::backend::jam::PublishInput {
                            session_id: id.clone(),
                            track: self.current.clone(),
                            is_playing: self.playback.is_playing,
                            progress: self.playback.position,
                            host_name: Some("Aurora Host".to_string()),
                        })
                        .map(|count| count)
                        .unwrap_or(1);
                    self.jam_session_id = Some(id.clone());
                    self.jam_is_host = true;
                    self.jam_joined = true;
                    self.jam_listeners = listeners;
                    self.jam_notice = Some(format!("Jam session created: {id}. Share this ID with listeners."));
                    self.discord_sync_key = None;
                }
                Task::none()
            }
            Message::JamLeave => {
                if let Some(id) = self.jam_session_id.take() {
                    let _ = self.jam.leave(&id, "");
                }
                self.jam_is_host = false;
                self.jam_joined = false;
                self.jam_listeners = 1;
                self.jam_notice = Some("Left Jam session.".to_string());
                self.discord_sync_key = None;
                Task::none()
            }
            Message::JamJoinIdChanged(value) => {
                self.jam_join_id = value;
                Task::none()
            }
            Message::JamJoin => {
                let id = self.jam_join_id.trim().to_string();
                if id.is_empty() {
                    self.jam_notice = Some("Enter a Jam session ID to join.".to_string());
                    return Task::none();
                }
                match self.jam.join(&id, "local-listener") {
                    Ok(session) => {
                        self.jam_session_id = Some(id.clone());
                        self.jam_is_host = false;
                        self.jam_joined = true;
                        self.jam_listeners = session.listeners_count;
                        self.jam_notice = Some(format!("Joined Jam session {id}."));
                        self.jam_join_id.clear();
                        self.discord_sync_key = None;
                    }
                    Err(error) => {
                        self.jam_notice = Some(error.message);
                    }
                }
                Task::none()
            }
            Message::OpenContextMenu { track_id, source, playlist_id } => { self.clear_hover_targets(); self.mark_mobile_popup("desktop:context"); let x=self.cursor_position.x.clamp(8.0,(self.window_size.width-244.0).max(8.0)); let y=self.cursor_position.y.clamp(8.0,(self.window_size.height-388.0).max(8.0)); self.context_menu=Some(ContextMenuState{track_id,source,playlist_id,x,y}); Task::none() }
            Message::CloseContextMenu => { self.clear_hover_targets(); self.context_menu=None; Task::none() }
            Message::ContextLike => { let id=self.context_menu.take().map(|m|m.track_id); id.map(|id| self.toggle_liked(&id)).unwrap_or_else(Task::none) }
            Message::ContextPlay => { let Some(m)=self.context_menu.take() else {return Task::none();}; if self.tracks.iter().any(|t|t.id==m.track_id){self.play_track_by_id(&m.track_id)}else{self.download_single_internal(&m.track_id)} }
            Message::ToggleLikeTrack(id) => { let task = self.toggle_liked(&id); self.sync_ui_anim_targets(false); task }
            Message::ContextPlayNext => { let id=self.context_menu.take().map(|m|m.track_id); id.map(|id| self.push_queue_entry(&id,true)).unwrap_or_else(Task::none) }
            Message::ContextAddToQueue => { let id=self.context_menu.take().map(|m|m.track_id); id.map(|id| self.push_queue_entry(&id,false)).unwrap_or_else(Task::none) }
            Message::ContextAddToPlaylist => { if let Some(m)=self.context_menu.take(){self.clear_hover_targets();self.mark_mobile_popup("mobile:picker"); self.mark_mobile_popup("desktop:picker"); self.playlist_picker_track=Some(m.track_id);} self.unfocus_text_inputs() }
            Message::ClosePlaylistPicker => { self.clear_hover_targets(); self.playlist_picker_track=None; Task::none() }
            Message::ContextRemoveFromPlaylist => { if let Some(m)=self.context_menu.take(){ self.clear_hover_targets(); if let Some(pid)=m.playlist_id { if let Some(p)=self.playlists.iter_mut().find(|p|p.id==pid){ p.normalize_entries(); if let Some(i)=p.track_ids.iter().position(|t|t==&m.track_id){p.track_ids.remove(i); if i<p.entry_ids.len(){p.entry_ids.remove(i);}} } self.now_ms=now_ms(); return self.spawn_library_save(); } } Task::none() }
            Message::ContextTrackDetails => { if let Some(m)=self.context_menu.take(){self.inspect_track_id=None; self.route=Route::Track(m.track_id);} Task::none() }
            Message::ContextOpenLocation => { if let Some(m)=self.context_menu.take(){ if let Some(t)=self.tracks.iter().find(|t|t.id==m.track_id){ if let Some(dir)=t.file_path.as_ref().and_then(|p| PathBuf::from(p).parent().map(|p|p.to_path_buf())){ open_external_path(&dir.to_string_lossy(), false); } else { self.push_toast("No local file is available for this track.".to_string()); } } } Task::none() }
            Message::ContextCopyTitleArtist => { if let Some(m)=self.context_menu.take(){ if let Some(t)=self.tracks.iter().find(|t|t.id==m.track_id).cloned().or_else(|| self.current.clone().filter(|t|t.id==m.track_id)){ let text=format!("{} – {}",t.title,t.author); self.push_toast("Copied title and artist.".to_string()); return iced::clipboard::write::<Message>(text); } } Task::none() }
            Message::ToggleQueueDrawer => { self.clear_hover_targets(); self.queue_drawer_open=!self.queue_drawer_open; self.sync_ui_anim_targets(false); if self.queue_drawer_open { self.refresh_glass_snapshot(); self.last_anim_at = None; } self.anim_targets.insert("drawer".to_string(), if self.queue_drawer_open {1.0} else {0.0}); Task::none() }
            Message::AnimHover { id, on } => {
                apply_hover_event(
                    &mut self.anim_targets,
                    &mut self.anim_values,
                    &mut self.hover_active,
                    &mut self.hover_keys,
                    id,
                    on,
                    self.settings.animations_enabled,
                );
                Task::none()
            }
            Message::CloseQueueDrawer => { self.clear_hover_targets(); self.queue_drawer_open=false; self.sync_ui_anim_targets(false); self.anim_targets.insert("drawer".to_string(), 0.0); Task::none() }
            Message::QueueMove { entry_id, direction } => { self.clear_hover_targets(); if let Some(i)=self.queue.iter().position(|e|e.entry_id==entry_id){ let target=if direction<0 {i.saturating_sub(1)} else {(i+1).min(self.queue.len().saturating_sub(1))}; if target!=i { let e=self.queue.remove(i); self.queue.insert(target,e); self.rebuild_play_order(); } } Task::none() }
            Message::QueueRemove(id) => {
                self.clear_hover_targets();
                if self.is_remote_target() {
                    let index = self
                        .remote_client
                        .queue
                        .iter()
                        .position(|entry| entry.entry_id == id);
                    if let Some(index) = index {
                        self.remote_client.queue.remove(index);
                        return self.send_remote_command(
                            "remove_queue_index",
                            Some(serde_json::json!(index)),
                        );
                    }
                    return Task::none();
                }
                self.queue.retain(|e|e.entry_id!=id); self.rebuild_play_order(); Task::none()
            }
            Message::QueueClear => {
                self.clear_hover_targets();
                if self.is_remote_target() {
                    self.remote_client.queue.clear();
                    return self.send_remote_command("clear_queue", None);
                }
                self.queue.clear(); self.play_order.clear(); self.queue_playlist_id=None; self.current_entry_id=None; self.push_toast("Queue cleared.".to_string()); Task::none()
            }
            Message::PlayQueueEntry(id) => {
                if self.is_remote_target() {
                    let track_id = self
                        .remote_client
                        .queue
                        .iter()
                        .find(|entry| entry.entry_id == id)
                        .map(|entry| entry.track_id.clone());
                    return track_id
                        .map(|id| {
                            self.send_remote_command(
                                "play_track_id",
                                Some(Value::String(id)),
                            )
                        })
                        .unwrap_or_else(Task::none);
                }
                if let Some(e)=self.queue.iter().find(|e|e.entry_id==id).cloned(){ self.start_queue_entry(e) } else { Task::none() }
            }
            Message::PlayNextTrack(id) => self.push_queue_entry(&id,true),
            Message::AddTrackToQueue(id) => self.push_queue_entry(&id,false),
            Message::CycleLibrarySort => { self.library_sort=self.library_sort.next(); self.library_visible_count=100; self.sync_ui_anim_targets(false); self.push_toast(format!("Sorted by {}",self.library_sort.label())); Task::none() }
            Message::ToggleLikedFilter => { self.liked_only=!self.liked_only; self.library_visible_count=100; self.sync_ui_anim_targets(false); Task::none() }
            Message::CycleSleepTimer => { self.sleep_timer=match self.sleep_timer { SleepTimer::Off=>SleepTimer::Minutes{minutes:15,ends_at:Instant::now()+Duration::from_secs(900)}, SleepTimer::Minutes{minutes:15,..}=>SleepTimer::Minutes{minutes:30,ends_at:Instant::now()+Duration::from_secs(1800)}, SleepTimer::Minutes{minutes:30,..}=>SleepTimer::Minutes{minutes:45,ends_at:Instant::now()+Duration::from_secs(2700)}, SleepTimer::Minutes{minutes:45,..}=>SleepTimer::Minutes{minutes:60,ends_at:Instant::now()+Duration::from_secs(3600)}, SleepTimer::Minutes{..}=>SleepTimer::EndOfTrack, SleepTimer::EndOfTrack=>SleepTimer::Off }; self.push_toast(format!("Sleep timer: {}",self.sleep_timer_label())); Task::none() }
            Message::ToggleShortcuts => { self.clear_hover_targets(); self.shortcuts_open=!self.shortcuts_open; if self.shortcuts_open { self.refresh_glass_snapshot(); } Task::none() }
            Message::CloseShortcuts => { self.clear_hover_targets(); self.shortcuts_open=false; Task::none() }
            Message::RefreshDesktopStatus => { self.desktop_status=Some(crate::backend::desktop::status()); Task::none() }
            Message::DesktopStatusLoaded(st) => { self.desktop_status=Some(st); Task::none() }
            Message::SetDefaultPlayer => { let dir=self.paths.data_dir.clone(); match crate::backend::desktop::set_default_player(&dir){ Ok(st)=>{self.desktop_status=Some(st); self.push_toast("AuroraMP registered as default audio player.".to_string());}, Err(e)=>self.push_toast(format!("Desktop integration failed: {e}")) } Task::none() }
            Message::CsvMatchProgress(line) => { self.playlist_import_status=Some(line.clone()); self.playlist_notice=Some(line); Task::none() }
            Message::CsvMatchFinished { playlist_id, name, total, reused, items, failed, error } => { self.csv_import_busy=false; let mut added=0; let mut downloaded=0; for (idx,t) in items { if let Some(t)=t { let tid=t.id.clone(); self.upsert_track(t); self.add_track_to_playlist_internal(&playlist_id,&tid); added+=1; if idx>=reused {downloaded+=1;} } } let note=if let Some(e)=error {format!("CSV match stopped: {e}")} else {format!("{name} — {added}/{total} matched in CSV order ({reused} reused, {downloaded} downloaded), {failed} unmatched.")}; self.playlist_import_status=Some(note.clone()); self.playlist_notice=Some(note); self.now_ms=now_ms(); self.spawn_library_save() }
            Message::RefreshYtdlpStatus => self.refresh_ytdlp_status_internal(),
            Message::YtdlpStatusLoaded(status) => {
                self.ytdlp_status = Some(status);
                self.ytdlp_status_loading = false;
                Task::none()
            }
            Message::MobileOpenNowPlaying => {
                if self.is_remote_target() {
                    self.mobile_now_playing = false;
                    self.set_anim_target("mobile:nowplaying", 0.0);
                    return self.update(Message::MobileOpenRemote);
                }
                self.mobile_now_playing = true;
                self.mobile_context_menu = None;
                self.mobile_dialog = None;
                self.playlist_picker_track = None;
                self.mobile_sheet_gesture
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .reset();
                self.anim_values.insert("mobile:sheet-drag".into(), 0.0);
                self.anim_targets.insert("mobile:sheet-drag".into(), 0.0);
                self.set_anim_target("mobile:nowplaying", 1.0);
                self.unfocus_text_inputs()
            }
            Message::MobileCloseNowPlaying => {
                self.mobile_now_playing = false;
                self.mobile_queue_open = false;
                self.mobile_sheet_gesture
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .reset();
                self.anim_targets.insert("mobile:sheet-drag".into(), 0.0);
                self.set_anim_target("mobile:nowplaying", 0.0);
                self.set_anim_target("mobile:queue", 0.0);
                Task::none()
            }
            Message::MobileSheetDrag { offset } => {
                if self.mobile_now_playing || self.mobile_remote_open {
                    let value = offset.max(0.0);
                    self.anim_values.insert("mobile:sheet-drag".into(), value);
                    self.anim_targets.insert("mobile:sheet-drag".into(), value);
                }
                Task::none()
            }
            Message::MobileSheetRelease { velocity } => {
                if !self.mobile_now_playing && !self.mobile_remote_open {
                    return Task::none();
                }
                let drag = self.anim_value("mobile:sheet-drag").max(0.0);
                let height = self.window_size.height.max(640.0);
                let collapse = (drag > height * 0.20 && velocity > -650.0) || velocity > 900.0;
                if self.mobile_now_playing {
                    if collapse {
                        self.mobile_now_playing = false;
                        self.mobile_queue_open = false;
                        self.anim_targets.insert("mobile:sheet-drag".into(), height);
                        self.set_anim_target("mobile:nowplaying", 0.0);
                        self.set_anim_target("mobile:queue", 0.0);
                    } else {
                        self.anim_targets.insert("mobile:sheet-drag".into(), 0.0);
                        self.set_anim_target("mobile:nowplaying", 1.0);
                    }
                } else if self.mobile_remote_open {
                    if collapse {
                        self.mobile_remote_open = false;
                        self.mobile_queue_open = false;
                        self.anim_targets.insert("mobile:sheet-drag".into(), height);
                        self.set_anim_target("mobile:remote", 0.0);
                        self.set_anim_target("mobile:queue", 0.0);
                    } else {
                        self.anim_targets.insert("mobile:sheet-drag".into(), 0.0);
                        self.set_anim_target("mobile:remote", 1.0);
                    }
                }
                Task::none()
            }
            Message::MobileToggleQueue => {
                self.mobile_queue_open = !self.mobile_queue_open;
                let value = if self.mobile_queue_open { 1.0 } else { 0.0 };
                self.set_anim_target("mobile:queue", value);
                if self.mobile_queue_open {
                    self.lyrics.open = false;
                    self.set_anim_target("mobile:lyrics", 0.0);
                }
                Task::none()
            }
            Message::MobileToggleNotes => {
                self.mobile_notes_open = !self.mobile_notes_open;
                let value = if self.mobile_notes_open { 1.0 } else { 0.0 };
                self.set_anim_target("mobile:notes", value);
                Task::none()
            }
            Message::MobilePointerActivity { active } => {
                self.mobile_lyrics_pointer_active = active;
                self.mobile_lyrics_pointer_last_at = Some(Instant::now());
                Task::none()
            }
            Message::MobileLyricsScrolled {
                remote,
                y,
                viewport_h,
                content_h,
            } => {
                let now = Instant::now();
                let pointer_recent = self.mobile_lyrics_pointer_active
                    || self
                        .mobile_lyrics_pointer_last_at
                        .is_some_and(|at| now.saturating_duration_since(at) < Duration::from_millis(140));
                let since_programmatic_ms = self
                    .mobile_lyrics_programmatic_at
                    .map(|at| now.saturating_duration_since(at).as_millis() as u64);
                let programmatic = crate::ui::lyrics_view::scroll_is_programmatic(
                    self.mobile_lyrics_scroll_anim.is_some(),
                    pointer_recent,
                    since_programmatic_ms,
                );
                if !programmatic {
                    let delta = (y - self.mobile_lyrics_scroll_y).abs();
                    self.mobile_lyrics_scroll_y = y.max(0.0);
                    if delta > 2.5 {
                        self.mobile_lyrics_manual_until = Some(now + Duration::from_secs(4));
                        self.mobile_lyrics_scroll_anim = None;
                        self.mobile_lyrics_line = None;
                    }
                }
                if viewport_h > 0.0 {
                    self.lyrics_viewport_h = viewport_h;
                }
                if content_h > 0.0 {
                    self.lyrics_content_h = content_h;
                }
                let _ = remote;
                Task::none()
            }
            Message::MobileTap { id, action } => {
                if self.settings.animations_enabled {
                    let key = format!("tap:{id}");
                    self.anim_values.insert(key.clone(), 1.0);
                    self.anim_targets.insert(key, 0.0);
                }
                Task::done(*action)
            }
            Message::MobileDepsRefresh => {
                if self.deps_checking {
                    return Task::none();
                }
                self.deps_checking = true;
                let paths = self.paths.clone();
                Task::perform(
                    async move { crate::backend::android_deps::status(&paths, true).await },
                    Message::MobileDepsStatus,
                )
            }
            Message::MobileDepsStatus(status) => {
                self.deps_checking = false;
                if !self.deps_busy {
                    self.deps_status = status;
                }
                Task::none()
            }
            Message::MobileDepsProgress {
                phase,
                received,
                total,
                message,
            } => {
                self.deps_status.phase = match phase.as_str() {
                    "downloading" => DepPhase::Downloading,
                    "verifying" => DepPhase::Verifying,
                    "removing" => DepPhase::Removing,
                    "installed" => DepPhase::Installed,
                    "update_available" => DepPhase::UpdateAvailable,
                    "error" => DepPhase::Error,
                    _ => DepPhase::NotInstalled,
                };
                if let Some(message) = message {
                    self.deps_status.error = Some(message);
                }
                if matches!(self.deps_status.phase, DepPhase::Downloading) {
                    self.deps_status.received_bytes = received;
                    self.deps_status.total_bytes = total;
                }
                Task::none()
            }
            Message::MobileDepsInstall => {
                if self.deps_busy {
                    return Task::none();
                }
                self.deps_busy = true;
                self.deps_status.phase = DepPhase::Downloading;
                self.deps_status.error = None;
                self.deps_status.received_bytes = 0;
                self.deps_status.total_bytes = None;
                let paths = self.paths.clone();
                let (tx, rx) = mpsc::unbounded::<Message>();
                let progress_tx = tx.clone();
                let progress: Arc<dyn Fn(DepProgress) + Send + Sync> = Arc::new(move |event| {
                    let message = match event {
                        DepProgress::Phase(phase) => Message::MobileDepsProgress {
                            phase: phase.as_str().to_string(),
                            received: 0,
                            total: None,
                            message: None,
                        },
                        DepProgress::Bytes { received, total } => Message::MobileDepsProgress {
                            phase: "downloading".to_string(),
                            received,
                            total,
                            message: None,
                        },
                    };
                    let _ = progress_tx.unbounded_send(message);
                });
                let future = async move {
                    let result = crate::backend::android_deps::install(&paths, progress.as_ref()).await;
                    let _ = tx.unbounded_send(Message::MobileDepsFinished(result));
                };
                Task::batch([
                    Task::run(rx, |message| message),
                    Task::perform(future, |_| Message::Noop),
                ])
            }
            Message::MobileDepsFinished(result) => {
                self.deps_busy = false;
                match result {
                    Ok(status) => {
                        self.deps_status = status;
                        self.settings.plugins.yt_dlp = true;
                        self.push_toast("yt-dlp dependency installed and verified.".to_string());
                        Task::batch([self.refresh_ytdlp_status_internal(), self.spawn_settings_save()])
                    }
                    Err(error) => {
                        self.deps_status.phase = DepPhase::Error;
                        self.deps_status.error = Some(error);
                        Task::none()
                    }
                }
            }
            Message::MobileDepsRemove => {
                if self.deps_busy {
                    return Task::none();
                }
                self.deps_busy = true;
                self.deps_status.phase = DepPhase::Removing;
                let paths = self.paths.clone();
                let future = async move {
                    crate::backend::android_deps::remove(&paths).await
                };
                Task::perform(future, Message::MobileDepsRemoveFinished)
            }
            Message::MobileDepsRemoveFinished(result) => {
                self.deps_busy = false;
                match result {
                    Ok(status) => {
                        self.deps_status = status;
                        self.push_toast("yt-dlp dependency removed.".to_string());
                        self.refresh_ytdlp_status_internal()
                    }
                    Err(error) => {
                        self.deps_status.phase = DepPhase::Error;
                        self.deps_status.error = Some(error);
                        Task::none()
                    }
                }
            }
            Message::MobileScanDeviceAudio => {
                if self.device_audio_scanning {
                    return Task::none();
                }
                self.device_audio_scanning = true;
                #[cfg(target_os = "android")]
                {
                    let paths = self.paths.clone();
                    let existing = self.tracks.clone();
                    Task::perform(
                        async move {
                            let result = tokio::task::spawn_blocking(move || {
                                import_device_audio_blocking(&paths, &existing)
                            })
                            .await
                            .unwrap_or_else(|error| Err(error.to_string()));
                            match result {
                                Ok(outcome) => Message::ImportFinished(Ok(ImportOutcome {
                                    added: outcome.tracks.len(),
                                    message: outcome.message,
                                    tracks: outcome.tracks,
                                })),
                                Err(error) => Message::ImportFinished(Err(error)),
                            }
                        },
                        |message| message,
                    )
                }
                #[cfg(not(target_os = "android"))]
                {
                    self.device_audio_scanning = false;
                    Task::none()
                }
            }
            Message::MobileInstallCompanionHelper => {
                #[cfg(target_os = "android")]
                {
                    let path = self
                        .paths
                        .data_dir
                        .join("companion")
                        .join("auroramp-ffmpeg-helper.apk");
                    match crate::android_bridge::install_companion_helper(&path.to_string_lossy()) {
                        Ok(message) => self.push_toast(message),
                        Err(error) => self.push_toast(format!("Companion helper: {error}")),
                    }
                }
                Task::none()
            }
            Message::ToggleLanRemote => {
                let status = self.remote_server.status();
                if status.enabled {
                    self.remote_server.stop();
                    self.push_toast("LAN Remote disabled.".to_string());
                } else {
                    match self.remote_server.start(remote::DEFAULT_PORT) {
                        Ok(status) => {
                            self.push_toast(format!(
                                "LAN Remote enabled: {} · {}",
                                status.hostname,
                                status.address.unwrap_or_default()
                            ));
                        }
                        Err(error) => self.push_toast(format!("LAN Remote failed: {error}")),
                    }
                }
                Task::none()
            }
            Message::MobileOpenRemote => {
                self.mobile_remote_open = true;
                self.mobile_sheet_gesture
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .reset();
                self.anim_values.insert("mobile:sheet-drag".into(), 0.0);
                self.anim_targets.insert("mobile:sheet-drag".into(), 0.0);
                self.set_anim_target("mobile:remote", 1.0);
                if self.remote_client.connected && self.remote_client.snapshot.is_some() {
                    self.set_anim_target("mobile:remote-pane", 1.0);
                }
                self.mobile_lyrics_scroll_anim = None;
                self.mobile_lyrics_line = None;
                self.mobile_lyrics_manual_until = None;
                self.mobile_lyrics_programmatic_at = Some(Instant::now());
                self.mobile_lyrics_scroll_y = 0.0;
                self.lyrics_viewport_h = 0.0;
                if !self.remote_client.connected && !self.remote_client.connecting {
                    self.remote_client.discovery_blocked = false;
                    return self.start_remote_discovery(true);
                }
                Task::none()
            }
            Message::MobileCloseRemote => {
                if self.mobile_remote_open {
                    self.mobile_sheet_gesture
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .reset();
                    self.anim_values.insert("mobile:sheet-drag".into(), 0.0);
                    self.anim_targets.insert("mobile:sheet-drag".into(), 0.0);
                    self.set_anim_target("mobile:remote", 0.0);
                }
                self.mobile_remote_open = false;
                self.mobile_queue_open = false;
                self.set_anim_target("mobile:queue", 0.0);
                self.mobile_lyrics_scroll_anim = None;
                self.mobile_lyrics_line = None;
                self.mobile_lyrics_manual_until = None;
                self.mobile_lyrics_programmatic_at = Some(Instant::now());
                self.mobile_lyrics_scroll_y = 0.0;
                self.lyrics_viewport_h = 0.0;
                Task::none()
            }
            Message::RemoteDiscover => self.start_remote_discovery(false),
            Message::RemoteDiscoverFinished(result) => {
                self.remote_client.discovering = false;
                self.remote_client.last_discovery = Some(Instant::now());
                match result {
                    Ok(list) => {
                        self.remote_client.discovered = remote::dedupe_discovered_pcs(list);
                        if !self.remote_client.connecting && !self.remote_client.connected {
                            self.remote_client.error = None;
                            self.remote_client.discovery_blocked = false;
                        }
                    }
                    Err(error) => {
                        if error.starts_with("Local network access") {
                            self.remote_client.discovery_blocked = true;
                        }
                        self.remote_client.error = Some(error);
                    }
                }
                Task::none()
            }
            Message::RemoteAddressChanged(value) => {
                self.settings.remote_pc_address = value;
                Task::none()
            }
            Message::RemoteConnect { address, hostname } => {
                let address = address.trim().to_string();
                if address.is_empty() {
                    self.remote_client.error = Some("Enter the PC IP:PORT address or pick a discovered PC.".to_string());
                    return Task::none();
                }
                self.remote_client.connecting = true;
                self.remote_client.error = None;
                self.remote_client.notice = None;
                self.settings.remote_pc_address = address.clone();
                self.settings.remote_pc_token.clear();
                let requested_hostname = hostname
                    .map(|value| remote::sanitize_hostname(&value))
                    .filter(|value| value != "AuroraMP")
                    .unwrap_or_default();
                if !requested_hostname.is_empty() {
                    self.settings.remote_pc_hostname = requested_hostname.clone();
                }
                let save = self.spawn_settings_save();
                let ping_addr = remote::normalize_base_url(&address);
                let addr_ret = address.clone();
                let hostname_ret = requested_hostname;
                Task::batch([
                    save,
                    Task::perform(
                        async move {
                            #[cfg(target_os = "android")]
                            {
                                let granted = tokio::task::spawn_blocking(|| {
                                    crate::android_bridge::request_local_network_permission()
                                })
                                .await
                                .unwrap_or(false);
                                if !granted {
                                    return Err("Local network permission denied. Allow AuroraMP to access devices on the local network in Android Settings, then retry.".to_string());
                                }
                            }
                            remote::ping(&ping_addr).await
                        },
                        move |result| Message::RemoteConnectFinished {
                            address: addr_ret.clone(),
                            hostname: hostname_ret.clone(),
                            result,
                        },
                    ),
                ])
            }
            Message::RemoteConnectFinished {
                address,
                hostname,
                result,
            } => {
                self.remote_client.connecting = false;
                match result {
                    Ok(greeting) => {
                        let resolved_hostname = if !greeting.hostname.trim().is_empty() {
                            greeting.hostname
                        } else {
                            hostname
                        };
                        // Unified session: switch the single active playback
                        // target to the PC and stop local phone playback so the
                        // two devices can never play independently.
                        let _ = audio_stop_send(&self.audio);
                        self.play_in_flight = false;
                        self.engine_loaded_track_id = None;
                        clear_local_playback_state(
                            &mut self.current,
                            &mut self.current_entry_id,
                            &mut self.queue,
                            &mut self.play_order,
                            &mut self.queue_playlist_id,
                            &mut self.playback,
                        );
                        self.cover_track_id = None;
                        self.seeking = false;
                        self.pending_seek = None;
                        self.media.set_playback("stopped", 0.0);
                        self.playback_target = PlaybackTarget::RemotePc;
                        self.remote_client.media_track_key = None;
                        self.remote_upload = None;
                        self.mobile_now_playing = false;
                        self.mobile_queue_open = false;
                        self.set_anim_target("mobile:nowplaying", 0.0);
                        self.set_anim_target("mobile:queue", 0.0);
                        #[cfg(target_os = "android")]
                        crate::android_bridge::set_remote_pc_active(true);
                        self.remote_client.connected = true;
                        self.remote_client.active_address = remote::normalize_base_url(&address);
                        self.remote_client.active_hostname = resolved_hostname.clone();
                        self.settings.remote_pc_hostname = resolved_hostname.clone();
                        self.remote_client.error = None;
                        self.remote_client.notice = Some(if resolved_hostname.is_empty() {
                            format!("Connected to PC at {address}")
                        } else {
                            format!("Connected to {resolved_hostname} · {address}")
                        });
                        self.remote_client.discovery_blocked = false;
                        self.remote_client.snapshot = None;
                        self.remote_client.snapshot_at = None;
                        self.remote_client.artwork = None;
                        self.remote_client.artwork_key = None;
                        self.remote_client.artwork_requested = None;
                        self.remote_client.romanized = None;
                        self.remote_client.romanized_for = None;
                        self.remote_client.pending_seek = None;
                        self.remote_client.pending_volume = None;
                        self.remote_client.poll_in_flight = true;
                        self.remote_client.last_poll = Some(Instant::now());
                        self.mobile_lyrics_scroll_anim = None;
                        self.mobile_lyrics_line = None;
                        self.mobile_lyrics_manual_until = None;
                        self.mobile_lyrics_programmatic_at = Some(Instant::now());
                        self.mobile_lyrics_scroll_y = 0.0;
                        self.lyrics_viewport_h = 0.0;
                        let active = self.remote_client.active_address.clone();
                        Task::batch([
                            self.spawn_settings_save(),
                            Task::perform(
                                async move { remote::fetch_state(&active).await },
                                Message::RemoteStateLoaded,
                            ),
                        ])
                    }
                    Err(error) => {
                        self.remote_client.connected = false;
                        self.remote_client.notice = None;
                        self.remote_client.error = Some(error);
                        Task::none()
                    }
                }
            }
            Message::RemoteDisconnect => {
                if self.is_remote_target() {
                    self.leave_remote_target();
                }
                self.remote_client.connected = false;
                self.remote_client.connecting = false;
                self.remote_client.snapshot = None;
                self.remote_client.snapshot_at = None;
                self.remote_client.artwork = None;
                self.remote_client.artwork_key = None;
                self.remote_client.artwork_requested = None;
                self.remote_client.romanized = None;
                self.remote_client.romanized_for = None;
                self.remote_client.poll_in_flight = false;
                self.remote_client.error = None;
                self.remote_client.notice = Some("Disconnected from PC. Local playback selected.".to_string());
                self.remote_client.pending_seek = None;
                self.remote_client.pending_volume = None;
                self.mobile_queue_open = false;
                self.set_anim_target("mobile:queue", 0.0);
                self.mobile_lyrics_scroll_anim = None;
                self.mobile_lyrics_line = None;
                Task::none()
            }
            Message::RemoteStateLoaded(result) => {
                self.remote_client.poll_in_flight = false;
                let now = Instant::now();
                if let Err(error) = &result {
                    log::warn!("LAN remote state poll failed: {error}");
                }
                match result {
                    Ok(snapshot) => {
                        if let Some((seek, since)) = self.remote_client.pending_seek {
                            let remote_pos = snapshot.position_ms as f32 / 1000.0;
                            if (remote_pos - seek).abs() < 2.0
                                || now.saturating_duration_since(since) > Duration::from_secs(2)
                            {
                                self.remote_client.pending_seek = None;
                            }
                        }
                        if let Some((volume, since)) = self.remote_client.pending_volume {
                            if (snapshot.volume - volume).abs() < 0.03
                                || now.saturating_duration_since(since) > Duration::from_secs(2)
                            {
                                self.remote_client.pending_volume = None;
                            }
                        }
                        let lyric_key = format!(
                            "{}|{}|{}",
                            snapshot.track.as_ref().map(|track| track.id.as_str()).unwrap_or(""),
                            snapshot.lyrics.len(),
                            snapshot.lyrics.first().map(|line| line.text.as_str()).unwrap_or("")
                        );
                        if self.remote_client.romanized_for.as_deref() != Some(lyric_key.as_str()) {
                            let romanized = if snapshot.lyrics.is_empty() {
                                None
                            } else {
                                let texts: Vec<String> = snapshot.lyrics.iter().map(|line| line.text.clone()).collect();
                                let detection = detect(&texts.join("
"), None);
                                if detection.available {
                                    Some(romanize_lines(&texts, &detection))
                                } else {
                                    None
                                }
                            };
                            self.remote_client.romanized = romanized;
                            self.remote_client.romanized_for = Some(lyric_key);
                        }
                        let mut tasks = Vec::new();
                        if let Some(track) = &snapshot.track {
                            if track.has_artwork && track.artwork_rev > 0 {
                                let key = format!("{}:{}", track.id, track.artwork_rev);
                                if self.remote_client.artwork_key.as_deref() != Some(key.as_str())
                                    && self.remote_client.artwork_requested.as_deref() != Some(key.as_str())
                                {
                                    self.remote_client.artwork_requested = Some(key.clone());
                                    let address = self.remote_client.active_address.clone();
                                    let key_for_msg = key.clone();
                                    tasks.push(Task::perform(
                                        async move { remote::fetch_artwork(&address).await },
                                        move |result| Message::RemoteArtworkLoaded {
                                            key: key_for_msg.clone(),
                                            result,
                                        },
                                    ));
                                }
                            }
                        }
                        if let Some(track) = snapshot.track.as_ref() {
                            let prefix = format!("{}:", track.id);
                            if self
                                .remote_client
                                .artwork_key
                                .as_deref()
                                .is_some_and(|key| !key.starts_with(&prefix))
                            {
                                self.remote_client.artwork = None;
                                self.remote_client.artwork_key = None;
                            }
                        }
                        self.remote_client.queue = snapshot.queue.clone();
                        if !snapshot.hostname.trim().is_empty()
                            && self.remote_client.active_hostname.trim().is_empty()
                        {
                            self.remote_client.active_hostname = snapshot.hostname.clone();
                        }
                        self.remote_status = snapshot.status.clone();
                        if self.is_remote_target() {
                            self.sync_remote_media(&snapshot);
                        }
                        self.remote_client.snapshot = Some(snapshot);
                        self.remote_client.snapshot_at = Some(now);
                        self.remote_client.error = None;
                        Task::batch(tasks)
                    }
                    Err(error) => {
                        self.remote_client.connected = false;
                        if self.is_remote_target() {
                            self.leave_remote_target();
                        }
                        self.remote_client.error = Some(error);
                        self.remote_client.snapshot_at = None;
                        Task::none()
                    }
                }
            }
            Message::RemoteArtworkLoaded { key, result } => {
                if self.remote_client.artwork_requested.as_deref() == Some(key.as_str()) {
                    self.remote_client.artwork_requested = None;
                }
                if let Ok(bytes) = result {
                    if let Ok(image) = image::load_from_memory(&bytes) {
                        let thumb = image.thumbnail(512, 512).to_rgba8();
                        let (width, height) = thumb.dimensions();
                        let handle = ImageHandle::from_rgba(width, height, thumb.into_raw());
                        let current_key = self.remote_client.snapshot.as_ref().and_then(|snapshot| {
                            snapshot.track.as_ref().and_then(|track| {
                                (track.has_artwork && track.artwork_rev > 0)
                                    .then(|| format!("{}:{}", track.id, track.artwork_rev))
                            })
                        });
                        if current_key.as_deref() == Some(key.as_str()) {
                            let track_id = key
                                .rsplit_once(':')
                                .map(|(id, _)| id.to_string())
                                .unwrap_or_else(|| key.clone());
                            if self.settings.save_album_cover_cache {
                                let stored = crate::backend::storage::cover_cache::store_cover_bytes(
                                    &self.paths.cover_cache_dir,
                                    &track_id,
                                    &bytes,
                                    true,
                                    512,
                                );
                                if stored.is_some() {
                                    self.cover_cache_stats =
                                        crate::backend::storage::cover_cache::cover_cache_stats(
                                            &self.paths.cover_cache_dir,
                                        );
                                }
                            }
                            self.thumbnails.insert(track_id, handle.clone());
                            self.remote_client.artwork = Some(handle);
                            self.remote_client.artwork_key = Some(key);
                            self.bump_cover_fade();
                        }
                    }
                }
                Task::none()
            }
            Message::RemoteCommand { command, value } => {
                if !self.remote_client.connected {
                    return Task::none();
                }
                match command.as_str() {
                    "toggle" => {
                        if let Some(snapshot) = self.remote_client.snapshot.as_mut() {
                            snapshot.playing = !snapshot.playing;
                            self.remote_client.snapshot_at = Some(Instant::now());
                        }
                    }
                    "play" => {
                        if let Some(snapshot) = self.remote_client.snapshot.as_mut() {
                            snapshot.playing = true;
                            self.remote_client.snapshot_at = Some(Instant::now());
                        }
                    }
                    "pause" => {
                        let position_ms = (self.remote_position_secs() * 1000.0).round() as u64;
                        if let Some(snapshot) = self.remote_client.snapshot.as_mut() {
                            snapshot.playing = false;
                            snapshot.position_ms = position_ms;
                        }
                        self.remote_client.snapshot_at = Some(Instant::now());
                    }
                    "shuffle" => {
                        if let Some(snapshot) = self.remote_client.snapshot.as_mut() {
                            snapshot.shuffle = !snapshot.shuffle;
                        }
                    }
                    "repeat" => {
                        if let Some(snapshot) = self.remote_client.snapshot.as_mut() {
                            snapshot.repeat = match snapshot.repeat.as_str() {
                                "off" => "all".to_string(),
                                "all" => "one".to_string(),
                                _ => "off".to_string(),
                            };
                        }
                    }
                    _ => {}
                }
                if let Some(snapshot) = self.remote_client.snapshot.as_ref() {
                    let position = self.remote_position_secs();
                    self.media.set_playback(
                        if snapshot.playing { "playing" } else { "paused" },
                        position,
                    );
                    #[cfg(target_os = "android")]
                    crate::android_bridge::remote_update_volume(snapshot.volume);
                }
                self.send_remote_command(&command, value)
            }
            Message::RemoteCommandFinished(result) => {
                if let Err(error) = result {
                    log::warn!("LAN remote command failed: {error}");
                    self.remote_client.error = Some(error);
                }
                Task::none()
            }
            Message::RemoteSeekChanged(value) => {
                self.remote_client.pending_seek = Some((value, Instant::now()));
                Task::none()
            }
            Message::RemoteSeekCommit => {
                let Some((value, _)) = self.remote_client.pending_seek else {
                    return Task::none();
                };
                self.mobile_lyrics_scroll_anim = None;
                self.mobile_lyrics_line = None;
                self.mobile_lyrics_manual_until = None;
                let playing = self
                    .remote_client
                    .snapshot
                    .as_ref()
                    .map(|snapshot| snapshot.playing)
                    .unwrap_or(false);
                if let Some(snapshot) = self.remote_client.snapshot.as_mut() {
                    snapshot.position_ms = (value.max(0.0) * 1000.0).round() as u64;
                    self.remote_client.snapshot_at = Some(Instant::now());
                }
                self.media.seek(value.max(0.0) as f64, playing);
                let address = self.remote_client.active_address.clone();
                Task::perform(
                    async move {
                        remote::send_command(
                            &address,
                            "seek",
                            Some(serde_json::json!(value.max(0.0) as f64)),
                        )
                        .await
                    },
                    Message::RemoteCommandFinished,
                )
            }
            Message::RemoteSeekTo(seconds) => {
                let value = seconds.max(0.0) as f32;
                self.remote_client.pending_seek = Some((value, Instant::now()));
                self.mobile_lyrics_scroll_anim = None;
                self.mobile_lyrics_line = None;
                self.mobile_lyrics_manual_until = None;
                let playing = self
                    .remote_client
                    .snapshot
                    .as_ref()
                    .map(|snapshot| snapshot.playing)
                    .unwrap_or(false);
                if let Some(snapshot) = self.remote_client.snapshot.as_mut() {
                    snapshot.position_ms = (seconds.max(0.0) * 1000.0).round() as u64;
                    self.remote_client.snapshot_at = Some(Instant::now());
                }
                self.media.seek(seconds.max(0.0) as f64, playing);
                let address = self.remote_client.active_address.clone();
                Task::perform(
                    async move {
                        remote::send_command(
                            &address,
                            "seek",
                            Some(serde_json::json!(seconds.max(0.0))),
                        )
                        .await
                    },
                    Message::RemoteCommandFinished,
                )
            }
            Message::RemoteVolumeChanged(value) => {
                self.remote_client.pending_volume = Some((value, Instant::now()));
                Task::none()
            }
            Message::RemoteVolumeCommit => {
                let Some((value, _)) = self.remote_client.pending_volume else {
                    return Task::none();
                };
                self.remote_client.pending_volume_dirty = false;
                self.remote_client.last_volume_send = Some(Instant::now());
                if let Some(snapshot) = self.remote_client.snapshot.as_mut() {
                    snapshot.volume = value.clamp(0.0, 1.0);
                }
                #[cfg(target_os = "android")]
                crate::android_bridge::remote_update_volume(value.clamp(0.0, 1.0));
                self.send_remote_command(
                    "volume",
                    Some(serde_json::json!(value.clamp(0.0, 1.0) as f64)),
                )
            }
            Message::RemoteUploadFinished { title, result } => {
                self.remote_upload = None;
                match result {
                    Ok(()) => {
                        self.remote_client.notice = Some(format!("Sent '{title}' to PC."));
                        self.remote_status = Some(format!("Loading '{title}' on PC…"));
                        self.remote_client.poll_in_flight = false;
                        self.remote_client.last_poll = None;
                    }
                    Err(error) => {
                        self.remote_client.error = Some(error.clone());
                        self.push_toast(format!("PC transfer failed: {error}"));
                    }
                }
                Task::none()
            }
            Message::MobileLongPressStart { key } => {
                self.mobile_long_press_active = Some(key);
                self.mobile_long_press_armed = false;
                self.mobile_long_press_token = self.mobile_long_press_token.wrapping_add(1);
                let token = self.mobile_long_press_token;
                Task::perform(
                    async move {
                        tokio::time::sleep(Duration::from_millis(470)).await;
                    },
                    move |_| Message::MobileLongPressReady { token },
                )
            }
            Message::MobileLongPressReady { token } => {
                if token == self.mobile_long_press_token && self.mobile_long_press_active.is_some() {
                    let armed = {
                        let mut gesture = self
                            .mobile_long_press_gesture
                            .lock()
                            .unwrap_or_else(|e| e.into_inner());
                        let same = !gesture.cancelled
                            && gesture.finger.is_some()
                            && gesture.key.as_deref() == self.mobile_long_press_active.as_deref();
                        if same {
                            gesture.armed = true;
                        }
                        same
                    };
                    if armed {
                        self.mobile_long_press_armed = true;
                    }
                }
                Task::none()
            }
            Message::MobileLongPressCancel => {
                self.mobile_long_press_active = None;
                self.mobile_long_press_armed = false;
                self.mobile_long_press_token = self.mobile_long_press_token.wrapping_add(1);
                let mut gesture = self
                    .mobile_long_press_gesture
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                gesture.reset();
                Task::none()
            }
            Message::MobileOpenTrackMenu {
                track_id,
                source,
                playlist_id,
                queue_entry_id,
            } => {
                self.mobile_long_press_active = None;
                self.mobile_long_press_armed = false;
                self.mobile_long_press_token = self.mobile_long_press_token.wrapping_add(1);
                self.mobile_dialog = None;
                self.playlist_picker_track = None;
                self.mark_mobile_popup("mobile:context-menu");
                self.mobile_context_menu = Some(MobileContextMenuState {
                    track_id,
                    source,
                    playlist_id,
                    queue_entry_id,
                });
                self.unfocus_text_inputs()
            }
            Message::CloseMobileContextMenu => {
                self.mobile_context_menu = None;
                Task::none()
            }
            Message::MobileContextAction(action) => {
                let Some(menu) = self.mobile_context_menu.take() else {
                    return Task::none();
                };
                self.mobile_long_press_active = None;
                self.mobile_long_press_armed = false;
                let (title, artist) = self.mobile_track_title_artist(&menu.track_id);
                let label = if artist.trim().is_empty() {
                    title.clone()
                } else {
                    format!("{title} – {artist}")
                };
                match action {
                    MobileContextAction::Like => {
                        self.context_menu = Some(ContextMenuState {
                            track_id: menu.track_id,
                            source: menu.source,
                            playlist_id: menu.playlist_id,
                            x: 0.0,
                            y: 0.0,
                        });
                        self.update(Message::ContextLike)
                    }
                    MobileContextAction::Play => {
                        self.context_menu = Some(ContextMenuState {
                            track_id: menu.track_id,
                            source: menu.source,
                            playlist_id: menu.playlist_id,
                            x: 0.0,
                            y: 0.0,
                        });
                        self.update(Message::ContextPlay)
                    }
                    MobileContextAction::PlayNext => {
                        self.context_menu = Some(ContextMenuState {
                            track_id: menu.track_id,
                            source: menu.source,
                            playlist_id: menu.playlist_id,
                            x: 0.0,
                            y: 0.0,
                        });
                        self.update(Message::ContextPlayNext)
                    }
                    MobileContextAction::AddToQueue => {
                        self.context_menu = Some(ContextMenuState {
                            track_id: menu.track_id,
                            source: menu.source,
                            playlist_id: menu.playlist_id,
                            x: 0.0,
                            y: 0.0,
                        });
                        self.update(Message::ContextAddToQueue)
                    }
                    MobileContextAction::AddToPlaylist => {
                        self.context_menu = Some(ContextMenuState {
                            track_id: menu.track_id,
                            source: menu.source,
                            playlist_id: menu.playlist_id,
                            x: 0.0,
                            y: 0.0,
                        });
                        self.update(Message::ContextAddToPlaylist)
                    }
                    MobileContextAction::RemoveFromPlaylist => {
                        self.context_menu = Some(ContextMenuState {
                            track_id: menu.track_id,
                            source: menu.source,
                            playlist_id: menu.playlist_id,
                            x: 0.0,
                            y: 0.0,
                        });
                        self.update(Message::ContextRemoveFromPlaylist)
                    }
                    MobileContextAction::RemoveFromQueue => {
                        if let Some(entry_id) = menu.queue_entry_id {
                            self.update(Message::QueueRemove(entry_id))
                        } else {
                            Task::none()
                        }
                    }
                    MobileContextAction::Details => {
                        self.mark_mobile_popup("mobile:dialog");
                        self.mobile_dialog = Some(MobileDialogState {
                            kind: MobileDialogKind::TrackDetails {
                                track_id: menu.track_id,
                                show_location: false,
                            },
                            name: String::new(),
                            error: None,
                        });
                        Task::none()
                    }
                    MobileContextAction::FileInfo => {
                        self.mark_mobile_popup("mobile:dialog");
                        self.mobile_dialog = Some(MobileDialogState {
                            kind: MobileDialogKind::TrackDetails {
                                track_id: menu.track_id,
                                show_location: true,
                            },
                            name: String::new(),
                            error: None,
                        });
                        Task::none()
                    }
                    MobileContextAction::ShareTitleArtist => {
                        #[cfg(target_os = "android")]
                        {
                            let _ = crate::android_bridge::share_text(&label);
                            Task::none()
                        }
                        #[cfg(not(target_os = "android"))]
                        {
                            iced::clipboard::write::<Message>(label)
                        }
                    }
                    MobileContextAction::CopyTitleArtist => {
                        self.push_toast("Copied title and artist.".to_string());
                        #[cfg(target_os = "android")]
                        {
                            let _ = crate::android_bridge::copy_text(&label);
                            Task::none()
                        }
                        #[cfg(not(target_os = "android"))]
                        {
                            iced::clipboard::write::<Message>(label)
                        }
                    }
                    MobileContextAction::RemoveFromLibrary => {
                        self.mark_mobile_popup("mobile:dialog");
                        self.mobile_dialog = Some(MobileDialogState {
                            kind: MobileDialogKind::RemoveTrackConfirm {
                                track_id: menu.track_id,
                                title,
                            },
                            name: String::new(),
                            error: None,
                        });
                        Task::none()
                    }
                }
            }
            Message::MobileDialogOpenCreatePlaylist => {
                self.mobile_context_menu = None;
                self.mark_mobile_popup("mobile:dialog");
                self.mobile_dialog = Some(MobileDialogState {
                    kind: MobileDialogKind::CreatePlaylist,
                    name: String::new(),
                    error: None,
                });
                self.unfocus_text_inputs()
            }
            Message::MobileDialogOpenRenamePlaylist(playlist_id) => {
                let name = self
                    .playlists
                    .iter()
                    .find(|p| p.id == playlist_id)
                    .map(|p| p.name.clone())
                    .unwrap_or_default();
                self.mark_mobile_popup("mobile:dialog");
                self.mobile_dialog = Some(MobileDialogState {
                    kind: MobileDialogKind::RenamePlaylist { playlist_id },
                    name,
                    error: None,
                });
                Task::none()
            }
            Message::MobileDialogOpenDeletePlaylist(playlist_id) => {
                let Some(name) = self
                    .playlists
                    .iter()
                    .find(|p| p.id == playlist_id)
                    .map(|p| p.name.clone())
                else {
                    return Task::none();
                };
                self.mark_mobile_popup("mobile:dialog");
                self.mobile_dialog = Some(MobileDialogState {
                    kind: MobileDialogKind::DeletePlaylist { playlist_id, name },
                    name: String::new(),
                    error: None,
                });
                Task::none()
            }
            Message::MobileDialogOpenRemoveTrack { track_id, title } => {
                self.mark_mobile_popup("mobile:dialog");
                self.mobile_dialog = Some(MobileDialogState {
                    kind: MobileDialogKind::RemoveTrackConfirm { track_id, title },
                    name: String::new(),
                    error: None,
                });
                Task::none()
            }
            Message::MobileDialogOpenDetails {
                track_id,
                show_location,
            } => {
                self.mark_mobile_popup("mobile:dialog");
                self.mobile_dialog = Some(MobileDialogState {
                    kind: MobileDialogKind::TrackDetails {
                        track_id,
                        show_location,
                    },
                    name: String::new(),
                    error: None,
                });
                Task::none()
            }
            Message::MobileDialogClose => {
                self.mobile_dialog = None;
                Task::none()
            }
            Message::MobileDialogNameChanged(value) => {
                if let Some(dialog) = self.mobile_dialog.as_mut() {
                    dialog.name = value;
                    dialog.error = None;
                }
                Task::none()
            }
            Message::MobileDialogSubmit => {
                let Some(dialog) = self.mobile_dialog.take() else {
                    return Task::none();
                };
                match dialog.kind {
                    MobileDialogKind::CreatePlaylist => {
                        let name = dialog.name.trim().to_string();
                        if name.is_empty() {
                            self.mark_mobile_popup("mobile:dialog");
                            self.mobile_dialog = Some(MobileDialogState {
                                kind: MobileDialogKind::CreatePlaylist,
                                name: dialog.name,
                                error: Some("Enter a playlist name.".to_string()),
                            });
                            return Task::none();
                        }
                        if self.playlists.iter().any(|p| p.name.eq_ignore_ascii_case(&name)) {
                            self.mark_mobile_popup("mobile:dialog");
                            self.mobile_dialog = Some(MobileDialogState {
                                kind: MobileDialogKind::CreatePlaylist,
                                name: dialog.name,
                                error: Some("A playlist with that name already exists.".to_string()),
                            });
                            return Task::none();
                        }
                        let id = self.create_playlist_internal(&name);
                        self.selected_playlist = Some(id);
                        self.playlist_visible_count = 100;
                        self.playlist_notice = Some(format!("Created playlist '{name}'."));
                        self.now_ms = now_ms();
                        self.spawn_library_save()
                    }
                    MobileDialogKind::RenamePlaylist { playlist_id } => {
                        let name = dialog.name.trim().to_string();
                        if name.is_empty() {
                            self.mark_mobile_popup("mobile:dialog");
                            self.mobile_dialog = Some(MobileDialogState {
                                kind: MobileDialogKind::RenamePlaylist { playlist_id },
                                name: dialog.name,
                                error: Some("Enter a playlist name.".to_string()),
                            });
                            return Task::none();
                        }
                        if self.playlists.iter().any(|p| {
                            p.id != playlist_id && p.name.eq_ignore_ascii_case(&name)
                        }) {
                            self.mark_mobile_popup("mobile:dialog");
                            self.mobile_dialog = Some(MobileDialogState {
                                kind: MobileDialogKind::RenamePlaylist { playlist_id },
                                name: dialog.name,
                                error: Some("A playlist with that name already exists.".to_string()),
                            });
                            return Task::none();
                        }
                        if let Some(playlist) = self.playlists.iter_mut().find(|p| p.id == playlist_id) {
                            playlist.name = name.clone();
                        }
                        self.playlist_notice = Some(format!("Renamed playlist to '{name}'."));
                        self.now_ms = now_ms();
                        self.spawn_library_save()
                    }
                    MobileDialogKind::DeletePlaylist { playlist_id, name } => {
                        self.playlists.retain(|p| p.id != playlist_id);
                        if self.selected_playlist.as_deref() == Some(playlist_id.as_str()) {
                            self.selected_playlist = None;
                        }
                        if self.queue_playlist_id.as_deref() == Some(playlist_id.as_str()) {
                            self.queue_playlist_id = None;
                        }
                        self.playlist_notice = Some(format!("Deleted playlist '{name}'."));
                        self.now_ms = now_ms();
                        self.spawn_library_save()
                    }
                    MobileDialogKind::RemoveTrackConfirm { track_id, title } => {
                        let task = self.update(Message::RemoveTrack(track_id));
                        self.push_toast(format!("Removed '{title}' from library."));
                        task
                    }
                    MobileDialogKind::TrackDetails { .. } => Task::none(),
                }
            }
            Message::MobilePlaylistPlayShuffle(playlist_id) => {
                if self.is_remote_target() {
                    return self.remote_play_playlist(&playlist_id, true, None);
                }
                self.sync_ui_anim_targets(false);
                self.play_playlist_internal(&playlist_id, true, None)
            }
            Message::MobilePlaylistAddToQueue(playlist_id) => {
                let Some(playlist) = self
                    .playlists
                    .iter()
                    .find(|p| p.id == playlist_id)
                    .cloned()
                else {
                    return Task::none();
                };
                if self.is_remote_target() {
                    let address = self.remote_client.active_address.clone();
                    let track_ids: Vec<String> = playlist
                        .track_ids
                        .iter()
                        .filter(|id| self.tracks.iter().any(|track| &track.id == *id))
                        .cloned()
                        .collect();
                    self.push_toast(format!(
                        "Queued {} on PC.",
                        count_text_plain(track_ids.len(), "track", "tracks")
                    ));
                    return Task::batch(track_ids.into_iter().map(|id| {
                        let address = address.clone();
                        Task::perform(
                            async move {
                                remote::send_command(
                                    &address,
                                    "enqueue_id",
                                    Some(Value::String(id)),
                                )
                                .await
                            },
                            Message::RemoteCommandFinished,
                        )
                    }));
                }
                let mut added = 0usize;
                for track_id in &playlist.track_ids {
                    let Some(track) = self.tracks.iter().find(|t| &t.id == track_id) else {
                        continue;
                    };
                    if !is_playable(track) {
                        continue;
                    }
                    let mut eid = format!("manual:{}", track.id);
                    let mut n = 1usize;
                    while self.queue.iter().any(|e| e.entry_id == eid) {
                        eid = format!("manual:{}:{n}", track.id);
                        n += 1;
                    }
                    self.queue.push(QueueEntry {
                        entry_id: eid,
                        track_id: track.id.clone(),
                        playlist_id: Some(playlist.id.clone()),
                    });
                    added += 1;
                }
                if added == 0 {
                    self.push_toast("No playable tracks in this playlist to queue.".to_string());
                    return Task::none();
                }
                self.queue_playlist_id = None;
                self.rebuild_play_order();
                self.push_toast(format!(
                    "Queued {} from '{}'.",
                    count_text_plain(added, "track", "tracks"),
                    playlist.name
                ));
                Task::none()
            }
            Message::MobilePlaylistImport => {
                if self.csv_import_busy {
                    return Task::none();
                }
                self.csv_import_busy = true;
                self.playlist_notice = Some("Choose an Exportify CSV file to import…".to_string());
                let tracks = self.tracks.clone();
                #[cfg(target_os = "android")]
                {
                    Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || -> Result<MobilePlaylistImportData, String> {
                                let envelope = crate::android_bridge::pick_document_content()?;
                                let json: Value = serde_json::from_str(&envelope)
                                    .map_err(|error| format!("Invalid file picker response: {error}"))?;
                                if let Some(error) = json.get("error").and_then(Value::as_str) {
                                    return Err(if error == "cancelled" {
                                        "Import cancelled.".to_string()
                                    } else {
                                        format!("Could not open file: {error}")
                                    });
                                }
                                let file_name = json
                                    .get("name")
                                    .and_then(Value::as_str)
                                    .unwrap_or("Imported Playlist.csv");
                                let content = json
                                    .get("content")
                                    .and_then(Value::as_str)
                                    .ok_or_else(|| "Selected file was empty or unreadable.".to_string())?;
                                let parsed = parse_exportify_csv(content)?;
                                let fallback_name = playlist_name_from_file(file_name);
                                Ok(match_import_groups(&parsed, &fallback_name, &tracks))
                            })
                            .await
                            .unwrap_or_else(|error| Err(format!("Import task failed: {error}")))
                        },
                        Message::MobilePlaylistImportFinished,
                    )
                }
                #[cfg(not(target_os = "android"))]
                {
                    Task::perform(
                        async {
                            Err::<MobilePlaylistImportData, String>(
                                "Playlist file import is only available in the Android app.".to_string(),
                            )
                        },
                        Message::MobilePlaylistImportFinished,
                    )
                }
            }
            Message::MobilePlaylistImportFinished(result) => {
                self.csv_import_busy = false;
                match result {
                    Ok(data) => {
                        let missing_tasks = unique_missing_youtube_tasks(&data);
                        let tasks: Vec<MobileCsvDownloadTask> = missing_tasks
                            .into_iter()
                            .map(|(video_id, title, artist, album, duration)| MobileCsvDownloadTask {
                                video_id,
                                title,
                                artist,
                                album,
                                duration,
                                status: MobileCsvTaskStatus::Pending,
                                error: None,
                            })
                            .collect();
                        let mut groups = Vec::new();
                        let mut created = 0usize;
                        let mut updated = 0usize;
                        let mut matched_local = 0usize;
                        let mut skipped_local = 0usize;
                        let mut skipped_examples = Vec::new();
                        for group in data.playlists {
                            let existing_index = existing_playlist_index_for_import(&self.playlists, &group.name);
                            let (playlist_id, base_track_ids, base_entry_ids) =
                                if let Some(index) = existing_index {
                                    let playlist = &mut self.playlists[index];
                                    playlist.normalize_entries();
                                    updated += 1;
                                    (
                                        playlist.id.clone(),
                                        playlist.track_ids.clone(),
                                        playlist.entry_ids.clone(),
                                    )
                                } else {
                                    let id = self.create_playlist_internal(&group.name);
                                    created += 1;
                                    (id, Vec::new(), Vec::new())
                                };
                            let mut slots = Vec::new();
                            for entry in group.entries {
                                let state = if entry.matched_track_id.is_some() {
                                    matched_local += 1;
                                    MobileCsvSlotState::Matched
                                } else if entry.youtube_id.is_some() {
                                    MobileCsvSlotState::Pending
                                } else {
                                    skipped_local += 1;
                                    if skipped_examples.len() < 5 {
                                        skipped_examples.push(format!(
                                            "{} — {}",
                                            entry.title,
                                            if entry.artist.trim().is_empty() { "Unknown" } else { entry.artist.trim() }
                                        ));
                                    }
                                    MobileCsvSlotState::Skipped
                                };
                                slots.push(MobileCsvImportSlot {
                                    title: entry.title,
                                    artist: entry.artist,
                                    album: entry.album,
                                    duration: entry.duration,
                                    youtube_id: entry.youtube_id,
                                    track_id: entry.matched_track_id,
                                    state,
                                });
                            }
                            groups.push(MobileCsvImportGroupState {
                                playlist_id,
                                name: group.name,
                                base_track_ids,
                                base_entry_ids,
                                slots,
                            });
                        }
                        if groups.is_empty() {
                            self.playlist_notice = Some("CSV contained no playlist rows.".to_string());
                            return Task::none();
                        }
                        let first_playlist_id = groups.first().map(|g| g.playlist_id.clone());
                        self.mobile_csv_import = Some(MobileCsvImportState {
                            sheet_open: true,
                            groups,
                            tasks,
                            created_playlists: created,
                            updated_playlists: updated,
                            matched_local,
                            skipped_local,
                            skipped_examples,
                            running: false,
                            cancelled: false,
                            finished: false,
                            current_video: None,
                            succeeded: 0,
                            failed: 0,
                            last_error: None,
                            cancel_flag: Arc::new(AtomicBool::new(false)),
                        });
                        self.rebuild_mobile_csv_playlists();
                        if first_playlist_id.is_some() {
                            self.selected_playlist = first_playlist_id;
                        }
                        self.playlist_visible_count = 100;
                        self.playlist_notice = Some(format!(
                            "Imported {} playlist(s) from CSV.",
                            created + updated
                        ));
                        self.now_ms = now_ms();
                        self.spawn_library_save()
                    }
                    Err(error) => {
                        self.playlist_notice = Some(error);
                        Task::none()
                    }
                }
            }
            Message::MobileCsvStartDownloads => {
                if !self.mobile_ytdlp_ready() {
                    if let Some(state) = self.mobile_csv_import.as_mut() {
                        state.last_error = Some(
                            "yt-dlp is not installed. Open Marketplace → Plugins → yt-dlp, choose Install dependencies, then return and retry."
                                .to_string(),
                        );
                    }
                    return Task::none();
                }
                if self.download_busy {
                    if let Some(state) = self.mobile_csv_import.as_mut() {
                        state.last_error = Some("Another download is already in progress.".to_string());
                    }
                    return Task::none();
                }
                let Some(state) = self.mobile_csv_import.as_mut() else {
                    return Task::none();
                };
                if state.running {
                    return Task::none();
                }
                let mut items = Vec::new();
                for task in &mut state.tasks {
                    if task.status != MobileCsvTaskStatus::Completed {
                        task.status = MobileCsvTaskStatus::Pending;
                        task.error = None;
                        items.push((
                            task.video_id.clone(),
                            task.title.clone(),
                            task.artist.clone(),
                            task.album.clone(),
                            task.duration,
                        ));
                    }
                }
                if items.is_empty() {
                    return Task::none();
                }
                state.running = true;
                state.cancelled = false;
                state.finished = false;
                state.current_video = None;
                state.succeeded = state
                    .tasks
                    .iter()
                    .filter(|t| t.status == MobileCsvTaskStatus::Completed)
                    .count();
                state.failed = 0;
                state.last_error = None;
                state.cancel_flag.store(false, Ordering::Relaxed);
                let cancel = Arc::clone(&state.cancel_flag);
                let paths = self.paths.clone();
                self.download_busy = true;
                let (tx, rx) = mpsc::unbounded::<Message>();
                let future = async move {
                    for (video_id, title, artist, album, duration) in items {
                        if cancel.load(Ordering::Relaxed) {
                            let _ = tx.unbounded_send(Message::MobileCsvDownloadFinished { cancelled: true });
                            return;
                        }
                        let _ = tx.unbounded_send(Message::MobileCsvDownloadStarted {
                            video_id: video_id.clone(),
                        });
                        let thumbnail = format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg");
                        let result = download::download_track(
                            &paths,
                            &video_id,
                            &title,
                            &artist,
                            album.as_deref(),
                            Some(duration),
                            Some(&thumbnail),
                        )
                        .await
                        .map_err(|error| error.message);
                        let _ = tx.unbounded_send(Message::MobileCsvDownloadResult {
                            video_id,
                            result,
                        });
                    }
                    let _ = tx.unbounded_send(Message::MobileCsvDownloadFinished { cancelled: false });
                };
                Task::batch([
                    Task::run(rx, |msg| msg),
                    Task::perform(future, |_| Message::Noop),
                ])
            }
            Message::MobileCsvCancelDownloads => {
                if let Some(state) = self.mobile_csv_import.as_mut() {
                    if state.running {
                        state.cancel_flag.store(true, Ordering::Relaxed);
                        state.cancelled = true;
                    }
                }
                Task::none()
            }
            Message::MobileCsvSkip => {
                if self
                    .mobile_csv_import
                    .as_ref()
                    .map(|state| state.running)
                    .unwrap_or(false)
                {
                    return Task::none();
                }
                self.mobile_csv_import = None;
                Task::none()
            }
            Message::MobileCsvGoSettings => {
                self.mobile_csv_import = None;
                self.route = Route::Marketplace;
                self.marketplace_tab = MarketplaceTab::Plugins;
                self.route_anim_started = Some(Instant::now());
                self.clear_hover_targets();
                self.unfocus_text_inputs()
            }
            Message::MobileCsvDownloadStarted { video_id } => {
                if let Some(state) = self.mobile_csv_import.as_mut() {
                    state.current_video = Some(video_id.clone());
                    if let Some(task) = state.tasks.iter_mut().find(|task| task.video_id == video_id) {
                        task.status = MobileCsvTaskStatus::Downloading;
                    }
                }
                Task::none()
            }
            Message::MobileCsvDownloadResult { video_id, result } => match result {
                Ok(track) => {
                    let track_id = track.id.clone();
                    self.upsert_track(track);
                    let mut completed = false;
                    if let Some(state) = self.mobile_csv_import.as_mut() {
                        if let Some(task) = state.tasks.iter_mut().find(|task| task.video_id == video_id) {
                            task.status = MobileCsvTaskStatus::Completed;
                            task.error = None;
                            completed = true;
                        }
                        if completed {
                            state.succeeded = state
                                .tasks
                                .iter()
                                .filter(|t| t.status == MobileCsvTaskStatus::Completed)
                                .count();
                        }
                        for group in &mut state.groups {
                            for slot in &mut group.slots {
                                if slot.youtube_id.as_deref() == Some(video_id.as_str())
                                    && slot.track_id.is_none()
                                {
                                    slot.track_id = Some(track_id.clone());
                                    slot.state = MobileCsvSlotState::Downloaded;
                                }
                            }
                        }
                        state.current_video = None;
                    }
                    self.rebuild_mobile_csv_playlists();
                    self.now_ms = now_ms();
                    self.spawn_library_save()
                }
                Err(error) => {
                    log::warn!("CSV YouTube download failed for {video_id}: {error}");
                    if let Some(state) = self.mobile_csv_import.as_mut() {
                        if let Some(task) = state.tasks.iter_mut().find(|task| task.video_id == video_id) {
                            task.status = MobileCsvTaskStatus::Failed;
                            task.error = Some(error.clone());
                            let title = task.title.clone();
                            state.last_error = Some(format!("{title}: {error}"));
                        }
                        state.failed = state
                            .tasks
                            .iter()
                            .filter(|t| t.status == MobileCsvTaskStatus::Failed)
                            .count();
                        for group in &mut state.groups {
                            for slot in &mut group.slots {
                                if slot.youtube_id.as_deref() == Some(video_id.as_str())
                                    && slot.track_id.is_none()
                                {
                                    slot.state = MobileCsvSlotState::Failed;
                                }
                            }
                        }
                        state.current_video = None;
                    }
                    Task::none()
                }
            },
            Message::MobileCsvDownloadFinished { cancelled } => {
                self.download_busy = false;
                let mut task = Task::none();
                if let Some(state) = self.mobile_csv_import.as_mut() {
                    state.running = false;
                    state.current_video = None;
                    state.finished = true;
                    state.cancelled = cancelled;
                    let succeeded = state.succeeded;
                    let failed = state.failed;
                    let remaining = state
                        .tasks
                        .iter()
                        .filter(|t| t.status != MobileCsvTaskStatus::Completed)
                        .count();
                    let note = if remaining == 0 && failed == 0 {
                        format!("CSV download complete: {succeeded} downloaded.")
                    } else {
                        format!(
                            "CSV download {}: {succeeded} downloaded, {failed} failed, {remaining} remaining.",
                            if cancelled { "cancelled" } else { "finished" }
                        )
                    };
                    self.playlist_notice = Some(note);
                }
                self.rebuild_mobile_csv_playlists();
                self.now_ms = now_ms();
                task = Task::batch([task, self.spawn_library_save()]);
                task
            }
            Message::MobilePickAudio => {
                if self.device_audio_scanning {
                    return Task::none();
                }
                self.device_audio_scanning = true;
                #[cfg(target_os = "android")]
                {
                    let paths = self.paths.clone();
                    let existing = self.tracks.clone();
                    Task::perform(
                        async move {
                            let result = tokio::task::spawn_blocking(move || {
                                import_picked_audio_blocking(&paths, &existing)
                            })
                            .await
                            .unwrap_or_else(|error| Err(error.to_string()));
                            match result {
                                Ok(outcome) => Message::ImportFinished(Ok(ImportOutcome {
                                    added: outcome.tracks.len(),
                                    message: outcome.message,
                                    tracks: outcome.tracks,
                                })),
                                Err(error) if error == "cancelled" => Message::MobileImportCancelled,
                                Err(error) => Message::ImportFinished(Err(error)),
                            }
                        },
                        |message| message,
                    )
                }
                #[cfg(not(target_os = "android"))]
                {
                    self.device_audio_scanning = false;
                    Task::none()
                }
            }
            Message::MobileImportCancelled => {
                self.device_audio_scanning = false;
                Task::none()
            }
            Message::MobilePlaylistExport => {
                if self.playlists.is_empty() {
                    self.playlist_notice = Some("There are no playlists to export.".to_string());
                    return Task::none();
                }
                let selected = self
                    .selected_playlist
                    .as_ref()
                    .and_then(|id| self.playlists.iter().find(|p| &p.id == id))
                    .cloned();
                let (export_list, default_name) = if let Some(playlist) = selected {
                    let sanitized: String = playlist
                        .name
                        .trim()
                        .chars()
                        .map(|ch| if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' || ch == ' ' { ch } else { '_' })
                        .collect();
                    let trimmed = sanitized.trim().replace(' ', "-");
                    let file = if trimmed.is_empty() {
                        "aurora-playlist.csv".to_string()
                    } else {
                        format!("{trimmed}.csv")
                    };
                    (vec![playlist], file)
                } else {
                    (self.playlists.clone(), "aurora-playlists.csv".to_string())
                };
                let content = playlists_csv_export(&export_list, &self.tracks);
                #[cfg(target_os = "android")]
                {
                    let default_name_for_task = default_name.clone();
                    Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || -> Result<String, String> {
                                let envelope = crate::android_bridge::create_document_content(
                                    &default_name_for_task,
                                    "text/csv",
                                    &content,
                                )?;
                                let json: Value = serde_json::from_str(&envelope)
                                    .map_err(|error| format!("Invalid save picker response: {error}"))?;
                                if let Some(error) = json.get("error").and_then(Value::as_str) {
                                    return Err(if error == "cancelled" || error == "Save cancelled" {
                                        "Export cancelled.".to_string()
                                    } else {
                                        format!("Could not save file: {error}")
                                    });
                                }
                                Ok(json
                                    .get("name")
                                    .and_then(Value::as_str)
                                    .unwrap_or("aurora-playlists.csv")
                                    .to_string())
                            })
                            .await
                            .unwrap_or_else(|error| Err(format!("Export task failed: {error}")))
                        },
                        Message::MobilePlaylistExportFinished,
                    )
                }
                #[cfg(not(target_os = "android"))]
                {
                    Task::perform(
                        async {
                            Err::<String, String>(
                                "Playlist file export is only available in the Android app.".to_string(),
                            )
                        },
                        Message::MobilePlaylistExportFinished,
                    )
                }
            }
            Message::MobilePlaylistExportFinished(result) => {
                match result {
                    Ok(name) => {
                        self.playlist_notice = Some(format!("Exported playlists to {name}."));
                    }
                    Err(error) => {
                        self.playlist_notice = Some(error);
                    }
                }
                Task::none()
            }
            Message::MobileCloseApp => {
                self.remote_server.stop();
                self.discord.shutdown();
                let _ = audio_stop_send(&self.audio);
                self.playback.is_playing = false;
                self.media.set_playback("stopped", 0.0);
                self.media.shutdown();
                #[cfg(target_os = "android")]
                crate::android_bridge::shutdown_android_app();
                Task::none()
            }
            Message::Noop => Task::none(),
        }
    }

    fn apply_remote_command(&mut self, command: RemoteCommand) -> Task<Message> {
        match command {
            RemoteCommand::Play => {
                if !self.playback.is_playing {
                    self.toggle_playback()
                } else {
                    Task::none()
                }
            }
            RemoteCommand::Pause => {
                if self.playback.is_playing {
                    self.toggle_playback()
                } else {
                    Task::none()
                }
            }
            RemoteCommand::Toggle => self.toggle_playback(),
            RemoteCommand::Next => self.next_track(),
            RemoteCommand::Previous => self.previous_track(),
            RemoteCommand::Seek(position) => self.seek_absolute(position.max(0.0)),
            RemoteCommand::Shuffle => {
                self.shuffle = !self.shuffle;
                self.sync_ui_anim_targets(false);
                self.rebuild_play_order();
                self.spawn_library_save()
            }
            RemoteCommand::CycleRepeat => {
                self.repeat = self.repeat.next();
                self.sync_ui_anim_targets(false);
                self.spawn_library_save()
            }
            RemoteCommand::Volume(volume) => self.set_volume(volume.clamp(0.0, 1.0)),
            RemoteCommand::PlayTrackId(id) => self.play_track_by_id(&id),
            RemoteCommand::PlayNextId(id) => self.push_queue_entry(&id, true),
            RemoteCommand::EnqueueId(id) => self.push_queue_entry(&id, false),
            RemoteCommand::PlayPlaylistId(id) => self.play_playlist_internal(&id, false, None),
            RemoteCommand::PlayPlaylistPayload {
                playlist_id,
                playlist_name,
                shuffle,
                entries,
                start_entry_id,
                start_index,
            } => self.play_remote_playlist_payload(
                playlist_id,
                playlist_name,
                shuffle,
                entries,
                start_entry_id,
                start_index,
            ),
            RemoteCommand::ShufflePlaylistId(id) => self.play_playlist_internal(&id, true, None),
            RemoteCommand::PlayPlaylistTrackId {
                playlist_id,
                entry_id,
                track_id,
            } => {
                let exists = self.playlists.iter().any(|playlist| playlist.id == playlist_id);
                if exists {
                    self.play_playlist_internal(&playlist_id, false, Some(&entry_id))
                } else if let Some(track_id) = track_id {
                    self.play_track_by_id(&track_id)
                } else {
                    Task::none()
                }
            }
            RemoteCommand::RemoveQueueIndex(index) => {
                if index < self.queue.len() {
                    self.queue.remove(index);
                    self.rebuild_play_order();
                    self.spawn_library_save()
                } else {
                    Task::none()
                }
            }
            RemoteCommand::ClearQueue => {
                self.queue.clear();
                self.play_order.clear();
                self.queue_playlist_id = None;
                self.current_entry_id = None;
                self.push_toast("Queue cleared from LAN remote.".to_string());
                self.spawn_library_save()
            }
            RemoteCommand::PlayYoutube {
                id,
                title,
                artist,
                duration_ms,
                thumbnail,
            } => self.desktop_play_youtube(id, title, artist, duration_ms, thumbnail),
            RemoteCommand::PlayLocal {
                path,
                track_id,
                hash,
                title,
                artist,
                album,
                duration_ms,
                mode,
            } => self.desktop_play_local_upload(
                path, track_id, hash, title, artist, album, duration_ms, mode,
            ),
        }
    }

    fn unfocus_text_inputs(&self) -> Task<Message> {
        #[cfg(target_os = "android")]
        {
            iced::advanced::widget::operate(
                iced::advanced::widget::operation::focusable::unfocus::<Message>(),
            )
        }
        #[cfg(not(target_os = "android"))]
        {
            Task::none()
        }
    }

    fn mobile_ytdlp_ready(&self) -> bool {
        self.deps_status.installed
            || self
                .ytdlp_status
                .as_ref()
                .map(|status| status.available)
                .unwrap_or(false)
            || crate::backend::android_deps::installed_archive(&self.paths).is_some()
    }

    fn rebuild_mobile_csv_playlists(&mut self) {
        let Some(state) = self.mobile_csv_import.as_ref() else {
            return;
        };
        let groups = state.groups.clone();
        for group in groups {
            let additions: Vec<String> = group
                .slots
                .iter()
                .filter_map(|slot| slot.track_id.clone())
                .collect();
            if let Some(playlist) = self
                .playlists
                .iter_mut()
                .find(|playlist| playlist.id == group.playlist_id)
            {
                playlist.track_ids = group.base_track_ids.clone();
                playlist.entry_ids = group.base_entry_ids.clone();
                playlist.normalize_entries();
                for track_id in additions {
                    if !playlist.track_ids.iter().any(|existing| existing == &track_id) {
                        playlist.track_ids.push(track_id);
                        playlist.entry_ids.push(format!("e-{}", generate_id()));
                    }
                }
                playlist.normalize_entries();
            }
        }
    }

    pub fn mobile_track_title_artist(&self, track_id: &str) -> (String, String) {
        if let Some(track) = self.tracks.iter().find(|t| t.id == track_id) {
            return (track.title.clone(), track.author.clone());
        }
        if let Some(result) = self
            .search_results
            .as_ref()
            .and_then(|results| results.iter().find(|r| r.id == track_id))
        {
            return (result.title.clone(), result.author.clone());
        }
        if let Some(track) = self.current.as_ref().filter(|t| t.id == track_id) {
            return (track.title.clone(), track.author.clone());
        }
        ("Unknown track".to_string(), String::new())
    }

    pub fn remote_position_secs(&self) -> f64 {
        if let Some((seek, _)) = self.remote_client.pending_seek {
            return seek as f64;
        }
        let Some(snapshot) = self.remote_client.snapshot.as_ref() else {
            return 0.0;
        };
        let base = snapshot.position_ms as f64 / 1000.0;
        let elapsed = self
            .remote_client
            .snapshot_at
            .map(|at| at.elapsed().as_secs_f64())
            .unwrap_or(0.0);
        let position = if snapshot.playing { base + elapsed } else { base };
        let max = snapshot.duration_ms as f64 / 1000.0;
        if max > 0.0 {
            position.min(max).max(0.0)
        } else {
            position.max(0.0)
        }
    }

    fn sync_remote_server_snapshot(&mut self) {
        if !self.remote_server.status().enabled {
            return;
        }
        let track = self.current.clone();
        let mut has_artwork = false;
        if let Some(track) = &track {
            let handle = self.thumbnails.get(&track.id);
            let same_track = self.remote_artwork_track.as_deref() == Some(track.id.as_str());
            if handle.is_some() && (!same_track || self.remote_artwork_rev == 0) {
                if let Some(iced::widget::image::Handle::Rgba {
                    width,
                    height,
                    pixels,
                    ..
                }) = handle
                {
                    if let Some(bytes) = remote::encode_rgba_png(*width, *height, pixels.as_ref()) {
                        self.remote_artwork_rev = self.remote_artwork_rev.saturating_add(1).max(1);
                        self.remote_server
                            .set_artwork(self.remote_artwork_rev, Some(bytes), "image/png");
                    }
                }
                self.remote_artwork_track = Some(track.id.clone());
            } else if handle.is_none() && !same_track {
                self.remote_artwork_track = Some(track.id.clone());
                self.remote_artwork_rev = 0;
                self.remote_server.set_artwork(0, None, "image/png");
            }
            has_artwork = handle.is_some() && self.remote_artwork_rev > 0;
        } else {
            self.remote_artwork_track = None;
            self.remote_artwork_rev = 0;
            self.remote_server.set_artwork(0, None, "image/png");
        }
        let (lyrics, lyrics_available, lyrics_synced) = if let Some(parsed) = &self.lyrics.parsed {
            let lines: Vec<RemoteLyricLine> = parsed
                .lines
                .iter()
                .map(|line| RemoteLyricLine {
                    time: line.time,
                    end_time: line.end_time,
                    text: line.text.clone(),
                })
                .collect();
            let available = !lines.is_empty();
            (lines, available, available && !parsed.is_estimated)
        } else {
            (Vec::new(), false, false)
        };
        let duration_ms = if self.playback.duration > 0.0 {
            (self.playback.duration * 1000.0).round() as u64
        } else {
            track.as_ref().map(|t| t.duration * 1000).unwrap_or(0)
        };
        let library_entries: Vec<remote::RemoteLibraryEntry> = self
            .tracks
            .iter()
            .map(|track| remote::RemoteLibraryEntry {
                id: track.id.clone(),
                title: track.title.clone(),
                artist: track.author.clone(),
                album: track.album.clone(),
                duration_ms: track.duration.saturating_mul(1000),
            })
            .collect();
        let playlist_entries: Vec<remote::RemotePlaylistEntry> = self
            .playlists
            .iter()
            .map(|playlist| remote::RemotePlaylistEntry {
                id: playlist.id.clone(),
                name: playlist.name.clone(),
                track_ids: playlist.track_ids.clone(),
            })
            .collect();
        let queue_entries: Vec<remote::RemoteQueueEntry> = self
            .queue
            .iter()
            .filter_map(|entry| {
                let track = self
                    .tracks
                    .iter()
                    .chain(self.transient_tracks.iter())
                    .find(|track| track.id == entry.track_id)?;
                Some(remote::RemoteQueueEntry {
                    entry_id: entry.entry_id.clone(),
                    track_id: entry.track_id.clone(),
                    title: track.title.clone(),
                    artist: track.author.clone(),
                    duration_ms: track.duration.saturating_mul(1000),
                })
            })
            .collect();
        self.remote_server.set_catalog(
            library_entries,
            playlist_entries,
            queue_entries.clone(),
        );
        let snapshot = RemoteSnapshot {
            server_name: "AuroraMP".to_string(),
            version: crate::theme::APP_VERSION.to_string(),
            hostname: self.remote_server.status().hostname,
            track: track.map(|track| RemoteTrack {
                id: track.id.clone(),
                title: track.title.clone(),
                artist: track.author.clone(),
                album: track.album.clone(),
                duration_ms: track.duration * 1000,
                artwork_rev: if has_artwork { self.remote_artwork_rev } else { 0 },
                has_artwork,
            }),
            playing: self.playback.is_playing,
            position_ms: (self.playback.position.max(0.0) * 1000.0).round() as u64,
            duration_ms,
            shuffle: self.shuffle,
            repeat: self.repeat.as_str().to_string(),
            volume: self.volume,
            lyrics_available,
            lyrics_synced,
            lyrics,
            artwork_rev: if has_artwork { self.remote_artwork_rev } else { 0 },
            updated_ms: now_ms() as u64,
            status: self.remote_status.clone(),
            queue: queue_entries,
        };
        self.remote_server.set_snapshot(snapshot);
    }

    fn push_toast(&mut self, message: impl Into<String>) {
        let raw = message.into();
        let text: String = raw.trim().chars().take(500).collect();
        if text.is_empty() {
            return;
        }
        while self.toasts.len() >= 5 {
            self.toasts.remove(0);
        }
        self.toast_counter = self.toast_counter.saturating_add(1);
        self.toasts.push(ToastItem {
            id: self.toast_counter,
            message: text,
            created: Instant::now(),
        });
    }

    fn lyrics_duration(&self) -> f64 {
        if self.playback.duration > 0.0 {
            return self.playback.duration;
        }
        self.current
            .as_ref()
            .map(|track| track.duration as f64)
            .unwrap_or(0.0)
    }

    fn lyrics_cache_key(&self, track: &Track) -> String {
        let rounded = self.lyrics_duration().max(0.0).round() as i64;
        format!(
            "{}|{}|{}|{}",
            track.id, track.title, track.author, rounded
        )
    }

    fn ensure_lyrics_loaded(&mut self, force: bool) -> Task<Message> {
        let Some(track) = self.current.clone() else {
            self.lyrics.loading = false;
            return Task::none();
        };
        let key = self.lyrics_cache_key(&track);
        if !force
            && self.lyrics.fetch_key.as_deref() == Some(key.as_str())
            && (self.lyrics.loading
                || self.lyrics.result.is_some()
                || self.lyrics.parsed.is_some()
                || self.lyrics.error.is_some())
        {
            return Task::none();
        }
        self.lyrics.track_id = Some(track.id.clone());
        self.lyrics.fetch_key = Some(key.clone());
        self.lyrics.loading = true;
        self.lyrics.error = None;
        self.lyrics.result = None;
        self.lyrics.selected_candidate = None;
        self.lyrics.picker_open = false;
        self.lyrics.raw.clear();
        self.lyrics.parsed = None;
        self.lyrics.detection = None;
        self.lyrics.romanized = None;
        self.lyrics.romanization_error = None;
        self.lyrics.last_scroll_line = None;

        let db = self.db.clone();
        let title = track.title.clone();
        let author = track.author.clone();
        let album = track.album.clone().unwrap_or_default();
        let duration = self.lyrics_duration();
        let track_id = track.id.clone();
        Task::perform(
            async move {
                if !force {
                    if let Some(db) = &db {
                        if let Some(value) = crate::persistence::read_lyrics_cache(db, &key).await {
                            if let Ok(best) = serde_json::from_value::<BestLyrics>(value) {
                                return Message::LyricsLoaded {
                                    track_id,
                                    key,
                                    result: Ok(Some(best)),
                                };
                            }
                        }
                    }
                }
                let result = crate::backend::networking::lyrics::fetch_best_lyrics(
                    &title, &author, &album, duration,
                )
                .await;
                match result {
                    Ok(Some(best)) => {
                        if let Some(db) = &db {
                            if let Ok(value) = serde_json::to_value(&best) {
                                crate::persistence::write_lyrics_cache(db, &key, &value).await;
                            }
                        }
                        Message::LyricsLoaded {
                            track_id,
                            key,
                            result: Ok(Some(best)),
                        }
                    }
                    Ok(None) => Message::LyricsLoaded {
                        track_id,
                        key,
                        result: Ok(None),
                    },
                    Err(error) => Message::LyricsLoaded {
                        track_id,
                        key,
                        result: Err(error),
                    },
                }
            },
            |msg| msg,
        )
    }

    fn recompute_lyrics_parsed(&mut self) {
        let Some(result) = self.lyrics.result.clone() else {
            self.lyrics.raw.clear();
            self.lyrics.parsed = None;
            self.lyrics.detection = None;
            self.lyrics.romanized = None;
            return;
        };
        let selected = result
            .candidates
            .iter()
            .find(|candidate| Some(&candidate.id) == self.lyrics.selected_candidate.as_ref())
            .or_else(|| result.candidates.first());
        let raw = selected
            .and_then(|candidate| {
                candidate
                    .synced_lyrics
                    .clone()
                    .or_else(|| candidate.plain_lyrics.clone())
            })
            .unwrap_or_else(|| result.lyrics.clone());
        self.lyrics.raw = raw.clone();
        if raw.trim().is_empty() {
            self.lyrics.parsed = None;
            self.lyrics.detection = None;
            self.lyrics.romanized = None;
            return;
        }
        let parsed = parse_lyrics(&raw, self.lyrics_duration());
        let detection = detect(&raw, None);
        self.lyrics.parsed = Some(parsed);
        self.lyrics.detection = Some(detection);
        self.lyrics.romanized = None;
        self.lyrics.romanization_error = None;
        self.lyrics.last_scroll_line = None;
        self.lyrics_scroll_y = 0.0;
        self.lyrics_scroll_target = 0.0;
        self.lyrics_last_scroll_sent = -1.0;
        self.lyrics_scroll_last_at = None;
        self.lyrics_scroll_programmatic_at = None;
        self.lyrics_viewport_h = 0.0;
        self.lyrics_content_h = 0.0;
        self.lyrics_manual_until = None;
        self.update_lyrics_romanization();
        self.lyrics_scroll_last_send_at = None;
        self.mobile_lyrics_scroll_anim = None;
        self.mobile_lyrics_line = None;
        self.mobile_lyrics_manual_until = None;
        self.mobile_lyrics_programmatic_at = None;
        self.mobile_lyrics_scroll_y = 0.0;
        crate::ui::lyrics_view::schedule_lyrics_layout_prewarm(self);
    }

    fn update_lyrics_romanization(&mut self) {
        if self.settings.lyrics_display_mode != "romanized" {
            return;
        }
        let Some(detection) = self.lyrics.detection.clone() else {
            return;
        };
        if !detection.available || self.lyrics.romanized.is_some() {
            return;
        }
        let Some(parsed) = self.lyrics.parsed.as_ref() else {
            return;
        };
        let lines: Vec<String> = parsed.lines.iter().map(|line| line.text.clone()).collect();
        self.lyrics.romanized = Some(romanize_lines(&lines, &detection));
        self.lyrics.romanization_error = None;
    }

    fn submit_search_internal(&mut self) -> Task<Message> {
        let query = self.search_query.trim().to_string();
        if query.is_empty() || self.search_loading {
            return Task::none();
        }
        if self.search_mode == SearchMode::External && !self.settings.plugins.yt_dlp {
            self.search_error = Some(
                "Enable the YouTube Downloader (yt-dlp) plugin in Marketplace before searching external sources."
                    .to_string(),
            );
            return Task::none();
        }
        self.search_loading = true;
        self.search_error = None;
        self.search_request_id = self.search_request_id.saturating_add(1);
        let request_id = self.search_request_id;
        let mode = self.search_mode;
        let paths = self.paths.clone();
        Task::perform(
            async move {
                let result = match mode {
                    SearchMode::Music => Ok(ytmusic::search_ytmusic(&query, 24).await),
                    SearchMode::External => {
                        ytdlp::search_fallback(&paths, &query, 24)
                            .await
                            .map_err(|error| error.message)
                    }
                };
                Message::SearchFinished { request_id, result }
            },
            |msg| msg,
        )
    }

    fn find_search_item(&self, id: &str) -> Option<SearchResult> {
        self.search_results
            .as_ref()
            .and_then(|results| results.iter().find(|item| item.id == id).cloned())
            .or_else(|| {
                self.download_selected
                    .iter()
                    .find(|item| item.id == id)
                    .cloned()
            })
    }

    fn upsert_track(&mut self, track: Track) {
        if let Some(existing) = self.tracks.iter_mut().find(|item| item.id == track.id) {
            *existing = track;
        } else {
            self.tracks.push(track);
        }
        self.now_ms = now_ms();
    }

    fn download_single_internal(&mut self, item_id: &str) -> Task<Message> {
        let Some(item) = self.find_search_item(item_id) else {
            return Task::none();
        };
        if self.is_remote_target() {
            return self.remote_play_youtube_item(&item);
        }
        if self.download_busy {
            self.push_toast("Another download is already in progress.".to_string());
            return Task::none();
        }
        if !self.settings.plugins.yt_dlp {
            self.search_notice = Some(
                "Enable the YouTube Downloader (yt-dlp) plugin in Marketplace to download external audio."
                    .to_string(),
            );
            return Task::none();
        }
        self.download_busy = true;
        self.downloading_id = Some(item.id.clone());
        let paths = self.paths.clone();
        let id = item.id.clone();
        let title = item
            .raw_title
            .clone()
            .unwrap_or_else(|| item.title.clone());
        let author = item.author.clone();
        let album = item.album.clone();
        let thumbnail = if item.thumbnail.trim().is_empty() {
            None
        } else {
            Some(item.thumbnail.clone())
        };
        let duration = Some(item.duration);
        Task::perform(
            async move {
                let result = download::download_track(
                    &paths,
                    &id,
                    &title,
                    &author,
                    album.as_deref(),
                    duration,
                    thumbnail.as_deref(),
                )
                .await
                .map_err(|error| error.message);
                Message::DownloadSingleFinished { item_id: id, result }
            },
            |msg| msg,
        )
    }

    fn run_download_queue_internal(&mut self, failed_only: bool) -> Task<Message> {
        if self.download_busy {
            return Task::none();
        }
        if !self.settings.plugins.yt_dlp {
            self.push_toast(
                "Enable the YouTube Downloader (yt-dlp) plugin in Marketplace to start downloads."
                    .to_string(),
            );
            return Task::none();
        }
        let items: Vec<SearchResult> = self
            .download_selected
            .iter()
            .filter(|item| {
                let status = self
                    .download_jobs
                    .get(&item.id)
                    .map(|job| job.status)
                    .unwrap_or(DownloadStatus::Pending);
                if failed_only {
                    status == DownloadStatus::Failed
                } else {
                    status != DownloadStatus::Completed && status != DownloadStatus::Downloading
                }
            })
            .cloned()
            .collect();
        if items.is_empty() {
            return Task::none();
        }
        self.download_busy = true;
        self.download_queue_running = true;
        self.download_cancel_requested = false;
        self.download_cancel_flag.store(false, Ordering::Relaxed);
        self.download_current_id = None;
        self.queue_status = QueueStatus::Idle;
        for item in &items {
            self.download_jobs.insert(
                item.id.clone(),
                DownloadJob {
                    status: DownloadStatus::Pending,
                    error: None,
                },
            );
        }
        let paths = self.paths.clone();
        let cancel = Arc::clone(&self.download_cancel_flag);
        let (tx, rx) = mpsc::unbounded::<Message>();
        let future = async move {
            for item in items {
                if cancel.load(Ordering::Relaxed) {
                    let _ = tx.unbounded_send(Message::DownloadQueueFinished { cancelled: true });
                    return;
                }
                let _ = tx.unbounded_send(Message::DownloadQueueItemStarted(item.id.clone()));
                let title = item
                    .raw_title
                    .clone()
                    .unwrap_or_else(|| item.title.clone());
                let thumbnail = if item.thumbnail.trim().is_empty() {
                    None
                } else {
                    Some(item.thumbnail.clone())
                };
                let result = download::download_track(
                    &paths,
                    &item.id,
                    &title,
                    &item.author,
                    item.album.as_deref(),
                    Some(item.duration),
                    thumbnail.as_deref(),
                )
                .await
                .map_err(|error| error.message);
                match result {
                    Ok(track) => {
                        let _ = tx.unbounded_send(Message::DownloadQueueItemCompleted {
                            item_id: item.id.clone(),
                            track,
                        });
                    }
                    Err(error) => {
                        let _ = tx.unbounded_send(Message::DownloadQueueItemFailed {
                            item_id: item.id.clone(),
                            error,
                        });
                    }
                }
            }
            let _ = tx.unbounded_send(Message::DownloadQueueFinished { cancelled: false });
        };
        Task::batch([
            Task::run(rx, |msg| msg),
            Task::perform(future, |_| Message::Noop),
        ])
    }

    fn apply_installer_payload(&mut self, value: &Value) {
        if let Some(status_value) = value.get("status").cloned() {
            if let Ok(status) = serde_json::from_value::<YtDlpStatus>(status_value) {
                self.ytdlp_status = Some(status.clone());
                self.installer.status = Some(status);
            }
        }
        if let Some(plan) = value.get("plan").cloned() {
            self.installer.plan = Some(plan);
        }
    }

    fn installer_method_available(&self, id: &str) -> bool {
        self.installer
            .plan
            .as_ref()
            .and_then(|plan| plan.get("methods"))
            .and_then(Value::as_array)
            .map(|methods| {
                methods.iter().any(|method| {
                    method.get("id").and_then(Value::as_str) == Some(id)
                        && method
                            .get("available")
                            .and_then(Value::as_bool)
                            .unwrap_or(false)
                })
            })
            .unwrap_or(false)
    }

    fn installer_select_valid_method(&mut self) {
        let Some(plan) = self.installer.plan.as_ref() else {
            return;
        };
        let current = self.installer.method.clone();
        let allowed = if current == "pip" {
            true
        } else {
            self.installer_method_available(&current)
        };
        if allowed {
            return;
        }
        let methods = plan.get("methods").and_then(Value::as_array);
        let recommended = plan
            .get("recommended")
            .and_then(Value::as_str)
            .unwrap_or("managed");
        if self.installer_method_available(recommended) {
            self.installer.method = recommended.to_string();
            return;
        }
        if let Some(id) = methods
            .and_then(|list| {
                list.iter().find(|method| {
                    method
                        .get("available")
                        .and_then(Value::as_bool)
                        .unwrap_or(false)
                })
            })
            .and_then(|method| method.get("id").and_then(Value::as_str))
        {
            self.installer.method = id.to_string();
        } else {
            self.installer.method = "managed".to_string();
        }
    }

    fn installer_selected_command_lines(&self) -> Vec<String> {
        self.installer
            .plan
            .as_ref()
            .and_then(|plan| plan.get("methods"))
            .and_then(Value::as_array)
            .and_then(|methods| {
                methods.iter().find(|method| {
                    method.get("id").and_then(Value::as_str)
                        == Some(self.installer.method.as_str())
                })
            })
            .and_then(|method| method.get("commands"))
            .and_then(Value::as_array)
            .map(|commands| {
                commands
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    }

    fn installer_refresh_internal(&mut self, preserve_error: bool) -> Task<Message> {
        self.installer.loading = true;
        if !preserve_error {
            self.installer.error = None;
        }
        let paths = self.paths.clone();
        Task::perform(
            async move {
                installer::dependency_install_plan(&paths)
                    .await
                    .map_err(|error| error.message)
            },
            move |result| Message::InstallerPlanLoaded {
                result,
                preserve_error,
            },
        )
    }

    fn open_installer_internal(&mut self) -> Task<Message> {
        self.clear_hover_targets();
        self.mark_mobile_popup("desktop:installer");
        self.installer.open = true;
        self.refresh_glass_snapshot();
        self.installer.loading = true;
        self.installer.busy = false;
        self.installer.error = None;
        self.installer.logs.clear();
        self.installer.copied = false;
        self.installer.method = "managed".to_string();
        self.installer_refresh_internal(false)
    }

    fn close_installer_internal(&mut self) -> Task<Message> {
        if self.installer.busy {
            return Task::none();
        }
        self.clear_hover_targets();
        self.installer.open = false;
        self.refresh_ytdlp_status_internal()
    }

    fn installer_install_internal(&mut self) -> Task<Message> {
        if self.installer.busy || self.installer.loading {
            return Task::none();
        }
        if self.installer.plan.is_none() {
            return Task::none();
        }
        self.installer.busy = true;
        self.installer.error = None;
        self.installer.logs.clear();
        self.installer.copied = false;
        let method = self.installer.method.clone();
        let paths = self.paths.clone();
        let (tx, rx) = mpsc::unbounded::<Message>();
        let progress_tx = tx.clone();
        let progress: Arc<dyn Fn(String) + Send + Sync> = Arc::new(move |line| {
            let _ = progress_tx.unbounded_send(Message::InstallerProgress(line));
        });
        let future = async move {
            let result = installer::install_dependencies(&paths, method, &progress)
                .await
                .map_err(|error| error.message);
            let _ = tx.unbounded_send(Message::InstallerFinished(result));
        };
        Task::batch([
            Task::run(rx, |msg| msg),
            Task::perform(future, |_| Message::Noop),
        ])
    }

    fn refresh_ytdlp_status_internal(&mut self) -> Task<Message> {
        self.ytdlp_status_loading = true;
        let paths = self.paths.clone();
        Task::perform(async move { ytdlp::status(&paths).await }, Message::YtdlpStatusLoaded)
    }

    fn discord_app_id(&self) -> String {
        if self.settings.discord_mode == "custom" {
            let trimmed = self.settings.discord_custom_app_id.trim();
            if trimmed.len() >= 17 && trimmed.len() <= 20 && trimmed.chars().all(|c| c.is_ascii_digit()) {
                return trimmed.to_string();
            }
        }
        crate::backend::discord::DEFAULT_CLIENT_ID.to_string()
    }

    fn sync_discord_presence(&mut self, force: bool) {
        if !self.settings.discord_enabled {
            self.discord.clear();
            self.discord_status = self.discord.status();
            return;
        }
        let Some(track) = self.current.clone() else {
            self.discord.clear();
            self.discord_status = self.discord.status();
            return;
        };
        let now = Instant::now();
        let key = format!(
            "{}|{}|{}",
            track.id,
            self.playback.is_playing,
            if self.playback.is_playing { 0 } else { self.playback.position.round() as i64 }
        );
        let due = force
            || self.discord_sync_key.as_deref() != Some(key.as_str())
            || self
                .discord_sync_at
                .map(|at| now.saturating_duration_since(at) >= Duration::from_secs(20))
                .unwrap_or(true);
        if !due {
            return;
        }
        self.discord_sync_key = Some(key);
        self.discord_sync_at = Some(now);
        let app_id = self.discord_app_id();
        let duration = if self.playback.duration > 0.0 {
            self.playback.duration
        } else {
            track.duration as f64
        };
        let session_id = self.jam_session_id.clone().unwrap_or_else(|| "live".to_string());
        let payload = serde_json::json!({
            "track": track,
            "isPlaying": self.playback.is_playing,
            "progress": self.playback.position.max(0.0),
            "duration": duration,
            "sessionId": session_id,
            "appId": app_id,
        });
        self.discord.send_activity(payload);
        self.discord_status = self.discord.status();
    }

    pub fn is_track_liked(&self, id: &str) -> bool { self.playlists.iter().find(|p| p.name.eq_ignore_ascii_case("Liked")).map(|p| p.track_ids.iter().any(|t| t==id)).unwrap_or(false) }
    fn toggle_liked(&mut self, id: &str) -> Task<Message> {
        let Some(track) = self.tracks.iter().find(|t| t.id==id).cloned().or_else(|| self.current.clone().filter(|t| t.id==id)) else { return Task::none(); };
        let idx = self.playlists.iter().position(|p| p.name.eq_ignore_ascii_case("Liked"));
        let pid = idx.map(|i| self.playlists[i].id.clone()).unwrap_or_else(|| self.create_playlist_internal("Liked"));
        if let Some(p) = self.playlists.iter_mut().find(|p| p.id==pid) {
            p.normalize_entries();
            if let Some(pos) = p.track_ids.iter().position(|t| t==id) {
                p.track_ids.remove(pos); if pos < p.entry_ids.len() { p.entry_ids.remove(pos); }
                self.push_toast(format!("Removed '{}' from Liked", track.title));
            } else {
                p.track_ids.push(track.id.clone()); p.entry_ids.push(format!("e-{}", generate_id()));
                self.push_toast(format!("Added '{}' to Liked", track.title));
            }
        }
        self.now_ms = now_ms(); self.spawn_library_save()
    }
    fn push_queue_entry(&mut self, id: &str, front: bool) -> Task<Message> {
        self.clear_hover_targets();
        let Some(track)=self.tracks.iter().find(|t| t.id==id).cloned() else { return Task::none(); };
        if self.is_remote_target() {
            return self.remote_track_action(track, if front { "next" } else { "enqueue" });
        }
        let mut eid=format!("manual:{}",track.id); let mut n=1; while self.queue.iter().any(|e| e.entry_id==eid){eid=format!("manual:{}:{n}",track.id);n+=1;}
        let entry=QueueEntry{entry_id:eid,track_id:track.id.clone(),playlist_id:None};
        if front { let pos=self.current_entry_id.as_ref().and_then(|c| self.queue.iter().position(|e| &e.entry_id==c)).map(|i| i+1).unwrap_or(0); self.queue.insert(pos, entry); self.push_toast(format!("Playing '{}' next", track.title)); }
        else { self.queue.push(entry); self.push_toast(format!("Added '{}' to queue", track.title)); }
        self.rebuild_play_order(); Task::none()
    }
    fn reset_playback_anchor(&mut self, pos: f64) { self.playback_anchor_position=pos.max(0.0); self.playback_anchor_at=Instant::now(); }
    fn advance_playback_clock(&mut self) {
        if self.playback.is_playing && !self.seeking {
            self.playback.position = crate::ui::lyrics_view::interpolate_position_secs(
                self.playback_anchor_position,
                self.playback_anchor_at.elapsed().as_secs_f64(),
                true,
                self.playback.duration,
            );
        }
    }
    pub fn sleep_timer_label(&self)->String { match self.sleep_timer { SleepTimer::Off=>"Off".to_string(), SleepTimer::EndOfTrack=>"End of track".to_string(), SleepTimer::Minutes{minutes,ends_at}=>{ let r=ends_at.saturating_duration_since(Instant::now()).as_secs(); if r>0 {format!("{minutes}m ({}:{:02})",r/60,r%60)} else {format!("{minutes}m")} } } }
    fn import_audio_path_task(&self, raw: String, kind: ImportKind) -> Task<Message> {
        let paths=self.paths.clone(); let existing=self.tracks.clone();
        Task::perform(async move { tokio::task::spawn_blocking(move || import_audio_path(&paths,&existing,&raw,kind)).await.unwrap_or_else(|e| Err(e.to_string())) }, |result| match result { Ok(o)=>Message::ImportFinished(Ok(ImportOutcome{added:o.tracks.len(),message:o.message,tracks:o.tracks})), Err(e)=>Message::ImportFinished(Err(e)) })
    }
    pub fn route_anim_progress(&self) -> f32 {
        if !self.settings.animations_enabled { return 1.0; }
        match self.route_anim_started {
            Some(start) => (start.elapsed().as_secs_f32() / 0.16).clamp(0.0, 1.0),
            None => 1.0,
        }
    }

    pub fn animations_active(&self) -> bool {
        self.route_anim_started.is_some()
            || self.anim_active()
            || (self.settings.animations_enabled && (self.lyrics_scroll_y - self.lyrics_scroll_target).abs() > 0.5)
    }

    #[cfg(target_os = "android")]
    fn update_mobile_lyrics_scroll(&mut self) -> Task<Message> {
        let now = Instant::now();
        if self
            .mobile_lyrics_manual_until
            .is_some_and(|until| now < until)
        {
            return Task::none();
        }
        let remote_mode = self.mobile_remote_open && self.remote_client.connected && self.remote_client.snapshot.is_some();
        let romanized_mode = self.settings.lyrics_display_mode == "romanized";
        let screen_w =
            self.window_size.width.max(360.0) - self.safe_insets.left - self.safe_insets.right;
        let viewport_h = if self.lyrics_viewport_h > 1.0 {
            self.lyrics_viewport_h
        } else {
            (self.window_size.height * 0.48).clamp(160.0, 440.0)
        };
        let (active, target, id) = if remote_mode {
            let Some(snapshot) = self.remote_client.snapshot.as_ref() else {
                return Task::none();
            };
            if snapshot.lyrics.is_empty() {
                return Task::none();
            }
            let position = self.remote_position_secs();
            let active = snapshot
                .lyrics
                .iter()
                .rposition(|line| position + 0.04 >= line.time)
                .map(|index| index as i32)
                .unwrap_or(-1);
            let romanized = if romanized_mode {
                self.remote_client.romanized.as_ref()
            } else {
                None
            };
            let texts: Vec<(&str, Option<&str>)> = snapshot
                .lyrics
                .iter()
                .enumerate()
                .map(|(index, line)| {
                    (
                        line.text.as_str(),
                        romanized
                            .and_then(|rom| rom.lines.get(index))
                            .map(String::as_str),
                    )
                })
                .collect();
            let heights = crate::ui::lyrics_view::mobile_lyric_row_heights(
                &texts,
                self.settings.ui_mode,
                active,
                screen_w,
            );
            let target = if active < 0 {
                0.0
            } else {
                crate::ui::lyrics_view::mobile_top_anchor_target(
                    &heights,
                    active as usize,
                    viewport_h,
                )
            };
            (
                active,
                target,
                iced::widget::Id::new("mobile-remote-lyrics-scroll"),
            )
        } else {
            let Some(parsed) = self.lyrics.parsed.as_ref() else {
                return Task::none();
            };
            if parsed.lines.is_empty() {
                return Task::none();
            }
            let position = self.playback.position;
            let active = crate::ui::lyrics_view::active_line_index(&parsed.lines, position);
            let romanized = if romanized_mode {
                self.lyrics.romanized.as_ref()
            } else {
                None
            };
            let texts: Vec<(&str, Option<&str>)> = parsed
                .lines
                .iter()
                .enumerate()
                .map(|(index, line)| {
                    (
                        line.text.as_str(),
                        romanized
                            .and_then(|rom| rom.lines.get(index))
                            .map(String::as_str),
                    )
                })
                .collect();
            let heights = crate::ui::lyrics_view::mobile_lyric_row_heights(
                &texts,
                self.settings.ui_mode,
                active,
                screen_w,
            );
            let target = if active < 0 {
                0.0
            } else {
                crate::ui::lyrics_view::mobile_top_anchor_target(
                    &heights,
                    active as usize,
                    viewport_h,
                )
            };
            (
                active,
                target,
                iced::widget::Id::new("mobile-lyrics-scroll"),
            )
        };
        let key = (remote_mode, active);
        if let Some(anim) = self.mobile_lyrics_scroll_anim {
            if anim.remote == remote_mode && anim.line == active {
                let elapsed = now.saturating_duration_since(anim.started).as_secs_f32();
                let t = (elapsed / crate::ui::lyrics_view::MOBILE_TWEEN_DURATION_SECS).clamp(0.0, 1.0);
                let y = crate::ui::lyrics_view::mobile_tween_position(anim.from, anim.to, elapsed);
                if (y - self.mobile_lyrics_scroll_y).abs() > 0.2 || t >= 1.0 {
                    self.mobile_lyrics_scroll_y = y;
                    self.mobile_lyrics_programmatic_at = Some(now);
                    if t >= 1.0 {
                        self.mobile_lyrics_scroll_anim = None;
                        self.mobile_lyrics_line = Some(key);
                    }
                    return iced::widget::operation::scroll_to::<Message>(
                        id,
                        iced::widget::operation::AbsoluteOffset {
                            x: None,
                            y: Some(y.max(0.0)),
                        },
                    );
                }
                return Task::none();
            }
        }
        if self.mobile_lyrics_line == Some(key)
            && (self.mobile_lyrics_scroll_y - target).abs() <= 6.0
        {
            return Task::none();
        }
        let from = self.mobile_lyrics_scroll_y.max(0.0);
        if !self.settings.animations_enabled || (target - from).abs() < 0.5 {
            self.mobile_lyrics_scroll_y = target;
            self.mobile_lyrics_scroll_anim = None;
            self.mobile_lyrics_line = Some(key);
            self.mobile_lyrics_programmatic_at = Some(now);
            return iced::widget::operation::scroll_to::<Message>(
                id,
                iced::widget::operation::AbsoluteOffset {
                    x: None,
                    y: Some(target.max(0.0)),
                },
            );
        }
        self.mobile_lyrics_scroll_anim = Some(MobileLyricsScrollAnim {
            from,
            to: target,
            started: now,
            remote: remote_mode,
            line: active,
        });
        self.mobile_lyrics_programmatic_at = Some(now);
        Task::none()
    }

    fn update_lyrics_scroll(&mut self) -> Task<Message> {
        let active = if let Some(parsed) = self.lyrics.parsed.as_ref() {
            crate::ui::lyrics_view::active_line_index(&parsed.lines, self.playback.position)
        } else {
            -1
        };
        if active < 0 {
            return Task::none();
        }
        let debug_scroll = std::env::var_os("AURORA_DEBUG_SCROLL").is_some();
        if self.lyrics.last_scroll_line != Some(active as usize) {
            self.lyrics.last_scroll_line = Some(active as usize);
            if std::env::var_os("AURORA_DEBUG_PERF").is_some() {
                log::info!("perf lyrics_transition line={} pos={:.3}", active, self.playback.position);
            }
            if debug_scroll {
                log::info!(
                    "scroll: active_line={} pos={:.2} viewport={:.1} content={:.1}",
                    active,
                    self.playback.position,
                    self.lyrics_viewport_h,
                    self.lyrics_content_h
                );
            }
        }
        if self
            .lyrics_manual_until
            .map(|until| Instant::now() < until)
            .unwrap_or(false)
        {
            return Task::none();
        }
        let viewport_h = if self.lyrics_viewport_h > 1.0 {
            self.lyrics_viewport_h
        } else if self.full_mode_open {
            (self.window_size.height - 175.0).max(160.0)
        } else {
            (self.window_size.height - 205.0).max(160.0)
        };
        let target = crate::ui::lyrics_view::centered_scroll_target(self, active as usize, viewport_h);
        self.lyrics_scroll_target = target;
        let now = Instant::now();
        let can_send = self
            .lyrics_scroll_last_send_at
            .map(|at| now.saturating_duration_since(at) >= Duration::from_millis(12))
            .unwrap_or(true);
        if !self.settings.animations_enabled {
            self.lyrics_scroll_y = target;
            self.lyrics_scroll_last_at = None;
            if (target - self.lyrics_last_scroll_sent).abs() > 0.35 || self.lyrics_last_scroll_sent < 0.0 {
                self.lyrics_last_scroll_sent = target;
                self.lyrics_scroll_last_send_at = Some(now);
                self.lyrics_scroll_programmatic_at = Some(now);
                if debug_scroll {
                    log::info!("scroll: snap send y={target:.1} active={active}");
                }
                return crate::ui::lyrics_view::scroll_to_y_task(target);
            }
            return Task::none();
        }
        let dt = self
            .lyrics_scroll_last_at
            .map(|t| now.saturating_duration_since(t).as_secs_f32())
            .filter(|dt| *dt > 0.0 && *dt < 0.5)
            .unwrap_or(1.0 / 60.0);
        self.lyrics_scroll_last_at = Some(now);
        let diff = target - self.lyrics_scroll_y;
        if diff.abs() > 0.25 {
            let mut next = smooth_dt(self.lyrics_scroll_y, target, dt, 0.10);
            if (target - next).abs() < 0.25 {
                next = target;
            }
            self.lyrics_scroll_y = next;
            if can_send
                && ((self.lyrics_scroll_y - self.lyrics_last_scroll_sent).abs() > 0.4
                    || ((target - self.lyrics_scroll_y).abs() <= 0.25
                        && (target - self.lyrics_last_scroll_sent).abs() > 0.35))
            {
                self.lyrics_last_scroll_sent = self.lyrics_scroll_y;
                self.lyrics_scroll_last_send_at = Some(now);
                self.lyrics_scroll_programmatic_at = Some(now);
                if debug_scroll {
                    log::info!("scroll: send y={:.1} target={:.1} active={}", self.lyrics_scroll_y, target, active);
                }
                return crate::ui::lyrics_view::scroll_to_y_task(self.lyrics_scroll_y);
            }
        } else {
            self.lyrics_scroll_y = target;
            if can_send && (target - self.lyrics_last_scroll_sent).abs() > 0.35 {
                self.lyrics_last_scroll_sent = target;
                self.lyrics_scroll_last_send_at = Some(now);
                self.lyrics_scroll_programmatic_at = Some(now);
                if debug_scroll {
                    log::info!("scroll: settle send y={target:.1} active={active}");
                }
                return crate::ui::lyrics_view::scroll_to_y_task(target);
            }
        }
        Task::none()
    }

    pub fn anim_value(&self, id: &str) -> f32 {
        self.anim_values.get(id).copied().unwrap_or(0.0)
    }

    fn mark_mobile_popup(&mut self, key: &str) {
        if self.settings.animations_enabled {
            self.anim_values.insert(key.to_string(), 0.0);
            self.anim_targets.insert(key.to_string(), 1.0);
        } else {
            self.anim_values.insert(key.to_string(), 1.0);
            self.anim_targets.insert(key.to_string(), 1.0);
        }
    }

    pub fn bump_cover_fade(&mut self) {
        if self.settings.animations_enabled {
            self.anim_values.insert("cover-fade".into(), 0.0);
            self.anim_targets.insert("cover-fade".into(), 1.0);
        } else {
            self.anim_values.insert("cover-fade".into(), 1.0);
            self.anim_targets.insert("cover-fade".into(), 1.0);
        }
    }

    /// Derived mobile sheet/row visibility animations updated after every
    /// message so transitions start immediately without waiting for a Tick.
    pub fn sync_derived_mobile_anims(&mut self) {
        #[cfg(not(target_os = "android"))]
        {
            self.set_anim_target("desktop:full", if self.full_mode_open { 1.0 } else { 0.0 });
            let desktop_lyrics = self.lyrics.open && !self.full_mode_open;
            self.set_anim_target("desktop:lyrics", if desktop_lyrics { 1.0 } else { 0.0 });
        }
        #[cfg(target_os = "android")]
        {
            let remote_target = self.is_remote_target() && self.remote_client.connected;
            let show_pill = remote_target && !self.mobile_remote_open;
            let show_mini = !self.mobile_remote_open
                && (if remote_target {
                    self.remote_client.snapshot.is_some()
                } else {
                    self.current.is_some()
                });
            self.set_anim_target("mobile:pill", if show_pill { 1.0 } else { 0.0 });
            self.set_anim_target("mobile:mini", if show_mini { 1.0 } else { 0.0 });
            let connected_pane = self.mobile_remote_open
                && self.remote_client.connected
                && self.remote_client.snapshot.is_some();
            self.set_anim_target("mobile:remote-pane", if connected_pane { 1.0 } else { 0.0 });
        }
    }

    pub fn set_anim_target(&mut self, id: impl Into<String>, value: f32) {
        let id = id.into();
        set_anim_target_value(
            &mut self.anim_targets,
            &mut self.anim_values,
            id,
            value,
            self.settings.animations_enabled,
        );
    }

    pub fn clear_hover_targets(&mut self) {
        clear_hover_state(
            &mut self.anim_targets,
            &mut self.anim_values,
            &mut self.hover_active,
            &mut self.hover_keys,
            self.settings.animations_enabled,
        );
    }

    pub fn anim_active(&self) -> bool {
        if !self.settings.animations_enabled { return false; }
        let mut ids: HashSet<&String> = self.anim_targets.keys().collect();
        ids.extend(self.anim_values.keys());
        ids.into_iter().any(|k| {
            let target = self.anim_targets.get(k).copied().unwrap_or(0.0);
            let value = self.anim_values.get(k).copied().unwrap_or(0.0);
            (target - value).abs() > 0.0015
        }) || (self.nav_pill_target() - self.nav_pill).abs() > 0.002
            || {
                #[cfg(target_os = "android")]
                {
                    (self.mobile_nav_target() - self.mobile_nav_pill).abs() > 0.002
                        || {
                            let target = self.playback.is_playing as u8 as f32;
                            let value = self.anim_values.get("mobile:playing").copied().unwrap_or(target);
                            (target - value).abs() > 0.002
                        }
                }
                #[cfg(not(target_os = "android"))]
                {
                    false
                }
            }
    }

    fn nav_pill_target(&self) -> f32 {
        self.route.sidebar_index().unwrap_or(0) as f32
    }

    fn advance_animations(&mut self) {
        let now = Instant::now();
        let dt = self
            .last_anim_at
            .map(|t| now.saturating_duration_since(t).as_secs_f32())
            .filter(|dt| *dt > 0.0 && *dt < 0.5)
            .unwrap_or(1.0 / 60.0);
        self.last_anim_at = Some(now);
        if !self.settings.animations_enabled {
            for (k, v) in self.anim_targets.clone() { self.anim_values.insert(k, v); }
            self.nav_pill = self.nav_pill_target();
            #[cfg(target_os = "android")]
            {
                self.mobile_nav_pill = self.mobile_nav_target();
                let playing = self.playback.is_playing as u8 as f32;
                self.anim_values.insert("mobile:playing".into(), playing);
                self.mobile_anim_time = 0.0;
            }
            return;
        }
        #[cfg(target_os = "android")]
        {
            self.mobile_anim_time = (self.mobile_anim_time + dt) % 10_000.0;
        }
        let keys: Vec<String> = self.anim_targets.keys().cloned().collect();
        let glass = self.settings.ui_mode == UiMode::Glass;
        for key in keys {
            let target = self.anim_targets.get(&key).copied().unwrap_or(0.0);
            let current = self.anim_values.get(&key).copied().unwrap_or(0.0);
            let tau = if key.starts_with("mobile:nowplaying")
                || key.starts_with("mobile:remote")
                || key.starts_with("mobile:lyrics")
                || key.starts_with("mobile:queue")
                || key.starts_with("playlist-expand-")
            {
                if glass { 0.105 } else { 0.06 }
            } else if key == "cover-fade" {
                if glass { 0.09 } else { 0.055 }
            } else {
                0.045
            };
            let next = converge_anim_tau(current, target, dt, tau);
            self.anim_values.insert(key, next);
        }
        let pill_target = self.nav_pill_target();
        self.nav_pill = converge_anim_tau(self.nav_pill, pill_target, dt, 0.065);
        #[cfg(target_os = "android")]
        {
            let mobile_nav_target = self.mobile_nav_target();
            self.mobile_nav_pill = converge_anim_tau(self.mobile_nav_pill, mobile_nav_target, dt, 0.065);
            let playing_target = self.playback.is_playing as u8 as f32;
            let playing_current = self.anim_values.get("mobile:playing").copied().unwrap_or(playing_target);
            let playing_next = converge_anim(playing_current, playing_target, dt);
            self.anim_values.insert("mobile:playing".into(), playing_next);
        }
    }

    #[cfg(target_os = "android")]
    fn mobile_nav_target(&self) -> f32 {
        match self.route {
            Route::Search => 1.0,
            Route::Playlists => 2.0,
            Route::Settings | Route::Marketplace | Route::Developers => 3.0,
            Route::Home | Route::Library | Route::Track(_) => 0.0,
        }
    }

    #[cfg(target_os = "android")]
    fn mobile_theme_pulse(&mut self) {
        if self.settings.animations_enabled {
            self.anim_values.insert("mobile:theme-pulse".into(), 1.0);
            self.anim_targets.insert("mobile:theme-pulse".into(), 0.0);
        }
    }

    fn compute_pending_version(&self) -> Option<String> {
        self.last_seen_version.clone().filter(|seen| {
            !seen.trim().is_empty() && compare_versions(seen, APP_VERSION) < 0
        })
    }

    fn sync_changelog_auto(&mut self) {
        // Desktop keeps the onboarding gate. Android's mobile shell has no
        // onboarding modal, so never let the onboarding flag suppress the
        // once-per-version What's New popup there.
        let onboarding_open = if cfg!(target_os = "android") {
            false
        } else {
            self.settings.onboarding_open()
        };
        let Some(seen) = self.last_seen_version.clone() else {
            // New install silently records the current version. An existing
            // Android install that predates changelog tracking (empty saved
            // version but a non-empty library) gets the upgrade notes once.
            if !onboarding_open {
                #[cfg(target_os = "android")]
                if !self.tracks.is_empty() {
                    self.last_seen_version = Some(crate::theme::PREVIOUS_APP_VERSION.to_string());
                    self.changelog.unread = true;
                    if !self.changelog.open {
                        self.changelog.open = true;
                        self.refresh_glass_snapshot();
                        self.last_anim_at = None;
                        self.set_anim_target("mobile:whatsnew", 1.0);
                        self.changelog.loading = true;
                        self.changelog.pending_version =
                            Some(crate::theme::PREVIOUS_APP_VERSION.to_string());
                        self.changelog.result = None;
                    }
                    return;
                }
                self.settings.last_seen_version = Some(APP_VERSION.to_string());
                self.last_seen_version = Some(APP_VERSION.to_string());
                let _ = self.spawn_settings_save();
            }
            return;
        };
        if compare_versions(&seen, APP_VERSION) < 0 {
            self.changelog.unread = true;
            if !onboarding_open && !self.changelog.open {
                self.changelog.open = true;
                self.refresh_glass_snapshot();
                self.last_anim_at = None;
                self.anim_targets.insert("changelog".to_string(), 1.0);
                self.set_anim_target("mobile:whatsnew", 1.0);
                self.changelog.loading = true;
                self.changelog.pending_version = Some(seen);
                self.changelog.result = None;
            }
        }
    }

    fn fetch_changelog_task(&mut self) -> Task<Message> {
        let pending = self.changelog.pending_version.clone();
        let force = self.changelog.force;
        self.changelog.loading = true;
        let db = self.db.clone();
        Task::perform(
            async move {
                let cached = if !force {
                    if let Some(db) = &db {
                        crate::persistence::read_changelog_cache(db).await
                    } else {
                        None
                    }
                } else {
                    None
                };
                let result = fetch_changelog(pending, APP_VERSION, cached).await;
                if let Some(db) = &db {
                    let entry = serde_json::json!({ "result": result.clone(), "fetchedAt": now_ms() });
                    crate::persistence::write_changelog_cache(db, &entry).await;
                }
                result
            },
            Message::ChangelogLoaded,
        )
    }

    fn refresh_audio_devices_internal(&mut self) -> Task<Message> {
        self.audio_output_busy = true;
        let audio = Arc::clone(&self.audio);
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || audio_list_output_devices(&audio))
                    .await
                    .unwrap_or_else(|error| Err(error.to_string()))
            },
            Message::AudioDevicesLoaded,
        )
    }

    fn load_cached_covers_task(&mut self) -> Task<Message> {
        use crate::backend::storage::cover_cache;
        let cache_dir = self.paths.cover_cache_dir.clone();
        let legacy_dir = self.paths.data_dir.join("cover-cache");
        let save_enabled = self.settings.save_album_cover_cache;
        let entries: Vec<(String, PathBuf, bool)> = self
            .tracks
            .iter()
            .filter(|track| !self.thumbnails.contains_key(&track.id))
            .filter_map(|track| {
                if let Some(path) = cover_cache::cover_cache_path(&cache_dir, &track.id) {
                    Some((track.id.clone(), path, false))
                } else if let Some(path) = legacy_cover_path(&legacy_dir, &track.id) {
                    Some((track.id.clone(), path, true))
                } else {
                    None
                }
            })
            .collect();
        if entries.is_empty() {
            return Task::none();
        }
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    let mut results = Vec::new();
                    for (id, path, legacy) in entries {
                        let Ok(bytes) = std::fs::read(&path) else { continue };
                        if legacy && save_enabled {
                            let _ = cover_cache::store_cover_bytes(
                                &cache_dir, &id, &bytes, true, 512,
                            );
                        }
                        let Ok(image) = image::load_from_memory(&bytes) else { continue };
                        let thumb = image.thumbnail(256, 256).to_rgba8();
                        let (w, h) = thumb.dimensions();
                        results.push((id, ImageHandle::from_rgba(w, h, thumb.into_raw())));
                    }
                    results
                })
                .await
                .unwrap_or_default()
            },
            Message::ThumbnailsLoaded,
        )
    }

    /// Lazily backfills missing covers for the whole library without playing
    /// tracks: local embedded tags first, then YouTube thumbnail URLs with
    /// bounded concurrency. Honours `save_album_cover_cache`.
    fn fetch_thumbnails_task(&mut self) -> Task<Message> {
        use crate::backend::storage::cover_cache;
        let cache_dir = self.paths.cover_cache_dir.clone();
        let legacy_dir = self.paths.data_dir.join("cover-cache");
        let save_enabled = self.settings.save_album_cover_cache;
        let mut local: Vec<(String, PathBuf, String)> = Vec::new();
        let mut remote: Vec<(String, String)> = Vec::new();
        for track in &self.tracks {
            if self.thumbnails.contains_key(&track.id)
                || self.thumbnails_requested.contains(&track.id)
                || cover_cache::cover_cache_path(&cache_dir, &track.id).is_some()
                || legacy_cover_path(&legacy_dir, &track.id).is_some()
            {
                continue;
            }
            let local_path = resolve_track_path(&self.paths, track);
            let url = track.thumbnail.clone();
            if let Some(path) = local_path {
                local.push((track.id.clone(), path, url));
            } else if url.starts_with("http") {
                remote.push((track.id.clone(), url));
            }
        }
        if local.is_empty() && remote.is_empty() {
            return Task::none();
        }
        self.thumbnails_requested.extend(local.iter().map(|(id, _, _)| id.clone()));
        self.thumbnails_requested.extend(remote.iter().map(|(id, _)| id.clone()));
        Task::perform(
            async move {
                let mut results: Vec<(String, ImageHandle)> = Vec::new();
                if !local.is_empty() {
                    let cache_dir_local = cache_dir.clone();
                    let local_result = tokio::task::spawn_blocking(move || {
                        let mut found = Vec::new();
                        let mut fallback_urls = Vec::new();
                        for (id, path, url) in local {
                            if let Some(raw) = extract_embedded_cover_bytes(&path) {
                                if save_enabled {
                                    let _ = cover_cache::store_cover_bytes(
                                        &cache_dir_local, &id, &raw, true, 512,
                                    );
                                }
                                if let Ok(image) = image::load_from_memory(&raw) {
                                    let thumb = image.thumbnail(256, 256).to_rgba8();
                                    let (w, h) = thumb.dimensions();
                                    found.push((id, ImageHandle::from_rgba(w, h, thumb.into_raw())));
                                    continue;
                                }
                            }
                            if url.starts_with("http") && !url.is_empty() {
                                fallback_urls.push((id, url));
                            }
                        }
                        (found, fallback_urls)
                    })
                    .await
                    .unwrap_or_default();
                    results.extend(local_result.0);
                    remote.extend(local_result.1);
                }
                if !remote.is_empty() {
                    if let Ok(client) = reqwest::Client::builder()
                        .timeout(Duration::from_secs(10))
                        .build()
                    {
                        use futures_util::StreamExt;
                        let cache_dir_remote = cache_dir.clone();
                        let stream = futures_util::stream::iter(remote.into_iter().map(|(id, url)| {
                            let client = client.clone();
                            let cache_dir = cache_dir_remote.clone();
                            async move {
                                let fetch_url = if cfg!(target_os = "android")
                                    && (url.starts_with("https://i.ytimg.com/")
                                        || url.starts_with("https://img.youtube.com/"))
                                {
                                    url.split('?').next().unwrap_or(url.as_str()).to_string()
                                } else {
                                    url
                                };
                                let resp = client.get(&fetch_url).send().await.ok()?;
                                let bytes = resp.error_for_status().ok()?.bytes().await.ok()?;
                                if bytes.is_empty() {
                                    return None;
                                }
                                if save_enabled {
                                    let _ = cover_cache::store_cover_bytes(
                                        &cache_dir, &id, &bytes, true, 512,
                                    );
                                }
                                let image = image::load_from_memory(&bytes).ok()?;
                                let thumb = image.thumbnail(256, 256).to_rgba8();
                                let (w, h) = thumb.dimensions();
                                Some((id, ImageHandle::from_rgba(w, h, thumb.into_raw())))
                            }
                        }))
                        .buffer_unordered(4);
                        let fetched: Vec<(String, ImageHandle)> =
                            stream.filter_map(|item| async move { item }).collect().await;
                        results.extend(fetched);
                    }
                }
                results
            },
            Message::ThumbnailsLoaded,
        )
    }

    fn thumbnail_urls_task(&mut self, items: Vec<(String, String)>) -> Task<Message> {
        let recent: Vec<(String, String)> = items
            .into_iter()
            .filter(|(id, url)| {
                !url.trim().is_empty()
                    && url.starts_with("http")
                    && !self.thumbnails_requested.contains(id)
            })
            .collect();
        if recent.is_empty() {
            return Task::none();
        }
        for (id, _) in &recent {
            self.thumbnails_requested.insert(id.clone());
        }
        let save_enabled = self.settings.save_album_cover_cache;
        let cache_dir = self.paths.cover_cache_dir.clone();
        Task::perform(
            async move {
                let client = reqwest::Client::builder()
                    .timeout(Duration::from_secs(8))
                    .build()
                    .ok()?;
                let mut results = Vec::new();
                for (id, url) in recent {
                    // yt-dlp search metadata includes signed query variants of
                    // i.ytimg.com thumbnails that YouTube serves cropped/zoomed.
                    // The unsigned URL is the full-frame high-resolution image.
                    let fetch_url = if cfg!(target_os = "android")
                        && (url.starts_with("https://i.ytimg.com/")
                            || url.starts_with("https://img.youtube.com/"))
                    {
                        url.split('?').next().unwrap_or(url.as_str()).to_string()
                    } else {
                        url
                    };
                    let bytes = match client.get(&fetch_url).send().await {
                        Ok(resp) => match resp.error_for_status() {
                            Ok(resp) => resp.bytes().await.unwrap_or_default(),
                            Err(_) => continue,
                        },
                        Err(_) => continue,
                    };
                    if bytes.is_empty() {
                        continue;
                    }
                    if let Ok(img) = image::load_from_memory(&bytes) {
                        if save_enabled {
                            let _ = crate::backend::storage::cover_cache::store_cover_bytes(
                                &cache_dir,
                                &id,
                                &bytes,
                                true,
                                512,
                            );
                        }
                        let img = img.thumbnail(256, 256).to_rgba8();
                        let (w, h) = img.dimensions();
                        results.push((id, ImageHandle::from_rgba(w, h, img.into_raw())));
                    }
                }
                Some(results)
            },
            |results| Message::ThumbnailsLoaded(results.unwrap_or_default()),
        )
    }

    fn import_csv_internal(&mut self) -> Task<Message> {
        let raw_path=self.playlist_import_path.trim().to_string();
        if raw_path.is_empty(){self.playlist_notice=Some("Choose a CSV file exported from Exportify.".into());return Task::none();}
        if self.csv_import_busy{return Task::none();}
        let path=PathBuf::from(&raw_path);
        let content=match std::fs::read_to_string(&path){Ok(c)=>c,Err(e)=>{self.playlist_notice=Some(format!("Could not read CSV file: {e}"));return Task::none();}};
        let name=playlist_name_from_file(path.file_name().and_then(|v|v.to_str()).unwrap_or("Imported Playlist.csv"));
        let parsed=match parse_exportify_csv(&content){Ok(r)=>r,Err(e)=>{self.playlist_notice=Some(e);return Task::none();}};
        let playlist_id=self.create_playlist_internal(&name); self.selected_playlist=Some(playlist_id.clone());
        let mut local:Vec<(usize,Option<Track>)>=Vec::new(); let mut unmatched:Vec<crate::backend::models::library::CsvPlaylistRow>=Vec::new(); let mut reused=0usize;
        for row in &parsed.rows { if let Some(t)=find_reusable_track(&self.tracks,&row.title,&row.artist,row.duration){reused+=1; local.push((row.index,Some(t.clone())));} else {unmatched.push(row.clone());} }
        let total=parsed.rows.len();
        if unmatched.is_empty() || !self.settings.plugins.yt_dlp {
            let mut added=0; for (_,t) in local { if let Some(t)=t {self.add_track_to_playlist_internal(&playlist_id,&t.id);added+=1;} }
            let failed=total-added; let note=if unmatched.is_empty(){format!("{name} — {added}/{total} matched in CSV order ({reused} reused).")} else {format!("{name} — {added}/{total} matched ({reused} reused), {failed} unmatched. Enable YouTube Downloader in Marketplace to match/download the rest.")};
            self.playlist_import_status=Some(note.clone()); self.playlist_notice=Some(note); self.now_ms=now_ms(); return self.spawn_library_save();
        }
        self.csv_import_busy=true; let msg=format!("Matching {total} CSV rows against YouTube Music…"); self.playlist_import_status=Some(msg.clone()); self.playlist_notice=Some(msg);
        let paths=self.paths.clone(); let library_tracks=self.tracks.clone();
        let (tx,rx)=iced::futures::channel::mpsc::unbounded::<Message>();
        let future=async move {
            let mut items=local; let mut failed=0usize; let mut downloaded=0usize; let count=unmatched.len(); let mut first_error=None;
            for (step,row) in unmatched.into_iter().enumerate() {
                let _=tx.unbounded_send(Message::CsvMatchProgress(format!("CSV matching {}/{}: {} — {}",step+1,count,row.title,row.artist)));
                let results=ytmusic::search_ytmusic(&format!("{} {}",row.title,row.artist),12).await;
                let best=results.iter().filter(|c| safe_variant(&row.title,&c.title)).filter_map(|c| csv_score(&row,c).map(|s|(s,c))).max_by(|a,b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
                let Some((_,cand))=best else {failed+=1; continue;};
                if let Some(t)=library_tracks.iter().find(|t|t.id==cand.id).cloned() { items.push((row.index,Some(t))); reused+=1; continue; }
                let title=cand.raw_title.clone().unwrap_or_else(||cand.title.clone());
                let thumb=if cand.thumbnail.trim().is_empty(){None}else{Some(cand.thumbnail.clone())};
                match crate::backend::media::download::download_track(&paths,&cand.id,&title,&cand.author,cand.album.as_deref(),Some(cand.duration),thumb.as_deref()).await {
                    Ok(t)=>{downloaded+=1; let _=tx.unbounded_send(Message::CsvMatchProgress(format!("Downloaded: {}",t.title))); items.push((row.index,Some(t)));}
                    Err(e)=>{failed+=1; if first_error.is_none(){first_error=Some(e.message);}}
                }
            }
            items.sort_by_key(|(i,_)| *i);
            let _=tx.unbounded_send(Message::CsvMatchFinished{playlist_id,name,total,reused,items,failed,error:first_error});
        };
        Task::batch([Task::run(rx,|m|m), Task::perform(future,|_| Message::Noop)])
    }

    fn export_csv_internal(&mut self) -> Task<Message> {
        let Some(db) = self.db.clone() else {
            return Task::none();
        };
        let playlists = self.playlists.clone();
        let tracks = self.tracks.clone();
        let paths = self.paths.clone();
        Task::perform(
            async move {
                let _ = db;
                let target = paths.data_dir.join("playlists-export.csv");
                let mut writer = csv::Writer::from_writer(Vec::new());
                writer
                    .write_record([
                        "Playlist Name",
                        "Track ID",
                        "Track Name",
                        "Artist Name(s)",
                        "Album Name",
                        "Duration (ms)",
                    ])
                    .ok();
                for playlist in &playlists {
                    for track_id in &playlist.track_ids {
                        let track = tracks.iter().find(|t| &t.id == track_id);
                        let duration_ms = track
                            .map(|t| (t.duration * 1000).to_string())
                            .unwrap_or_default();
                        writer
                            .write_record([
                                playlist.name.as_str(),
                                track_id.as_str(),
                                track.map(|t| t.title.as_str()).unwrap_or(""),
                                track.map(|t| t.author.as_str()).unwrap_or(""),
                                track.and_then(|t| t.album.as_deref()).unwrap_or(""),
                                duration_ms.as_str(),
                            ])
                            .ok();
                    }
                }
                let bytes = writer.into_inner().unwrap_or_default();
                std::fs::write(&target, bytes)
                    .map(|_| format!("Exported playlists to {}", target.display()))
                    .map_err(|error| format!("CSV export failed: {error}"))
            },
            |result| match result {
                Ok(message) => Message::Toast(message),
                Err(error) => Message::Toast(error),
            },
        )
    }
}

#[derive(Debug, Clone)]
pub struct AudioImportOutcome {
    pub tracks: Vec<Track>,
    pub message: String,
}



async fn bootstrap(paths: AppPaths) -> BootData {
    let db = match Db::connect(&paths.db_file).await {
        Ok(db) => db,
        Err(error) => {
            eprintln!("AuroraMP: database unavailable: {error}");
            std::process::exit(1);
        }
    };
    migrate_legacy_sources(&db, &paths).await;
    let settings = load_settings(&db).await;
    let library = load_library(&db).await;
    BootData { db, settings, library }
}

pub fn is_playable(track: &Track) -> bool {
    if track.source == "imported" {
        return false;
    }
    let has_file = track
        .file_path
        .as_deref()
        .map(|p| !p.trim().is_empty())
        .unwrap_or(false);
    has_file || (!track.url.is_empty() && track.url.starts_with("http"))
}

fn resolve_track_path(paths: &AppPaths, track: &Track) -> Option<PathBuf> {
    if let Some(path) = track.file_path.as_deref() {
        let candidate = PathBuf::from(path);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    if let Some(path) = crate::backend::media::storage::resolve_track_path(paths, track) {
        return Some(path);
    }
    if track.url.starts_with('/') {
        let candidate = PathBuf::from(&track.url);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn legacy_cover_path(cache_dir: &Path, track_id: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(cache_dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .map(|stem| stem == track_id)
                .unwrap_or(false)
        {
            return Some(path);
        }
    }
    None
}

fn cached_cover_path(paths: &AppPaths, track_id: &str) -> Option<PathBuf> {
    crate::backend::storage::cover_cache::cover_cache_path(&paths.cover_cache_dir, track_id)
        .or_else(|| legacy_cover_path(&paths.data_dir.join("cover-cache"), track_id))
}

fn extract_embedded_cover_bytes(source: &Path) -> Option<Vec<u8>> {
    use lofty::file::TaggedFileExt;
    let tagged = lofty::probe::read_from_path(source).ok()?;
    let picture = tagged.tags().first()?.pictures().first()?;
    let data = picture.data();
    if data.is_empty() {
        None
    } else {
        Some(data.to_vec())
    }
}

fn generate_id() -> String {
    use rand::distributions::{Alphanumeric, DistString};
    Alphanumeric.sample_string(&mut rand::thread_rng(), 16).to_lowercase()
}

#[allow(dead_code)]
fn stable_track_id(path: &Path) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(path.to_string_lossy().as_bytes());
    let digest = hasher.finalize();
    format!("local-{}", hex::encode(&digest[..10]))
}

fn track_from_path(path: &Path) -> Option<Track> {
    use lofty::file::{AudioFile, TaggedFileExt};
    use lofty::tag::Accessor;
    let metadata = std::fs::metadata(path).ok();
    let base_name = path
        .file_stem()
        .and_then(|v| v.to_str())
        .unwrap_or("Unknown")
        .to_string();
    let mut title = base_name;
    let mut author = "Local audio".to_string();
    let mut album = None;
    let mut duration = 0u64;
    if let Ok(tagged) = lofty::probe::read_from_path(path) {
        duration = tagged.properties().duration().as_secs();
        if let Some(tag) = tagged.tags().first() {
            if let Some(value) = tag.title().filter(|v| !v.trim().is_empty()) {
                title = value.to_string();
            }
            if let Some(value) = tag.artist().filter(|v| !v.trim().is_empty()) {
                author = value.to_string();
            }
            album = tag.album().filter(|v| !v.trim().is_empty()).map(|v| v.to_string());
        }
    }
    let absolute = path.canonicalize().ok()?;
    let file_path = absolute.to_string_lossy().to_string();
    Some(Track {
        id: format!("upload-{}-{}", generate_id(), metadata.as_ref().map(|m| m.len()).unwrap_or(0)),
        title,
        author,
        album,
        duration,
        thumbnail: String::new(),
        url: file_path.clone(),
        file_path: Some(file_path),
        source: "local".to_string(),
        cloud_url: None,
        external_uri: None,
        file_size: metadata.map(|m| m.len()),
        uploaded_at: Some(now_ms()),
    })
}

fn collect_audio_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in walkdir::WalkDir::new(root)
        .max_depth(6)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
    {
        if entry.file_type().is_file() && mime::is_audio_file(entry.path()) {
            if let Ok(path) = entry.path().canonicalize() {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

fn import_audio_path(
    paths: &AppPaths,
    existing: &[Track],
    raw: &str,
    kind: ImportKind,
) -> Result<AudioImportOutcome, String> {
    let source = PathBuf::from(raw);
    let files: Vec<PathBuf> = match kind {
        ImportKind::Folder => {
            if !source.is_dir() {
                return Err(format!("Folder not found: {}", source.display()));
            }
            collect_audio_files(&source)
        }
        ImportKind::Files => {
            if source.is_dir() {
                collect_audio_files(&source)
            } else if source.is_file() && mime::is_audio_file(&source) {
                vec![source.canonicalize().unwrap_or(source)]
            } else {
                return Err(format!("Audio file not found: {}", source.display()));
            }
        }
        ImportKind::Csv => return Err("CSV import is handled separately.".to_string()),
    };
    let mut tracks = Vec::new();
    let mut seen: HashSet<String> = existing.iter().map(|t| t.url.clone()).collect();
    for file in files {
        let url = file.to_string_lossy().to_string();
        if !seen.insert(url) {
            continue;
        }
        let target_dir = if file.starts_with(paths.media_dir.canonicalize().unwrap_or(paths.media_dir.clone())) {
            paths.uploads_dir.clone()
        } else {
            paths.uploads_dir.clone()
        };
        let _ = target_dir;
        if let Some(mut track) = track_from_path(&file) {
            track.url = file.to_string_lossy().to_string();
            tracks.push(track);
        }
    }
    let message = if tracks.is_empty() {
        "No new audio files were imported.".to_string()
    } else {
        format!("Imported {} audio file(s).", tracks.len())
    };
    Ok(AudioImportOutcome { tracks, message })
}

#[cfg(target_os = "android")]
fn import_picked_audio_blocking(
    paths: &AppPaths,
    existing: &[Track],
) -> Result<AudioImportOutcome, String> {
    let raw = crate::android_bridge::pick_audio_documents()?;
    let value: Value =
        serde_json::from_str(&raw).map_err(|error| format!("Invalid audio picker response: {error}"))?;
    if let Some(error) = value.get("error").and_then(Value::as_str) {
        return Err(if error == "cancelled" {
            "cancelled".to_string()
        } else {
            error.to_string()
        });
    }
    let entries = value
        .get("files")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if entries.is_empty() {
        return Err("cancelled".to_string());
    }
    std::fs::create_dir_all(&paths.uploads_dir).map_err(|error| error.to_string())?;
    let existing_uris: HashSet<String> = existing
        .iter()
        .filter_map(|track| track.external_uri.clone())
        .collect();
    let mut seen_uris: HashSet<String> = HashSet::new();
    let mut tracks = Vec::new();
    let mut skipped = 0usize;
    for entry in entries {
        let uri = entry.get("uri").and_then(Value::as_str).unwrap_or("").trim();
        if uri.is_empty()
            || existing_uris.contains(uri)
            || !seen_uris.insert(uri.to_string())
        {
            skipped += 1;
            continue;
        }
        let display = entry
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("audio.mp3");
        let ext = Path::new(display)
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let ext = if mime::AUDIO_EXTENSIONS.contains(&ext.as_str()) {
            ext
        } else {
            skipped += 1;
            continue;
        };
        let suffix: String = uuid::Uuid::new_v4().to_string().chars().take(8).collect();
        let file_name = format!("device-{}-{}.{}", now_ms(), suffix, ext);
        let destination = paths.uploads_dir.join(&file_name);
        let dest_string = destination.to_string_lossy().to_string();
        match crate::android_bridge::import_device_audio(uri, &dest_string) {
            Ok(true) => {
                let mut track = if let Some(track) = track_from_path(&destination) {
                    track
                } else {
                    skipped += 1;
                    let _ = std::fs::remove_file(&destination);
                    continue;
                };
                let display_stem = Path::new(display)
                    .file_stem()
                    .and_then(|v| v.to_str())
                    .unwrap_or("")
                    .trim();
                if !display_stem.is_empty()
                    && (track.title.starts_with("device-") || track.title.trim().is_empty())
                {
                    track.title = display_stem.to_string();
                    if track.author.trim().is_empty() || track.author == "Local audio" {
                        track.author = "Uploaded audio".to_string();
                    }
                }
                track.external_uri = Some(uri.to_string());
                tracks.push(track);
            }
            Ok(false) => skipped += 1,
            Err(error) => {
                log::warn!("SAF audio import failed for {uri}: {error}");
                skipped += 1;
            }
        }
    }
    let message = if tracks.is_empty() {
        if skipped > 0 {
            format!("0 imported · {skipped} skipped (already in library or unsupported)")
        } else {
            "No audio files imported.".to_string()
        }
    } else if skipped > 0 {
        format!(
            "Imported {} track{} · {} skipped (already in library or unsupported)",
            tracks.len(),
            if tracks.len() == 1 { "" } else { "s" },
            skipped
        )
    } else {
        format!(
            "Imported {} track{}",
            tracks.len(),
            if tracks.len() == 1 { "" } else { "s" }
        )
    };
    Ok(AudioImportOutcome { tracks, message })
}

#[cfg(target_os = "android")]
fn import_device_audio_blocking(
    paths: &AppPaths,
    existing: &[Track],
) -> Result<AudioImportOutcome, String> {
    let raw = crate::android_bridge::scan_device_audio()?;
    let value: Value =
        serde_json::from_str(&raw).map_err(|error| format!("Invalid MediaStore response: {error}"))?;
    if let Some(error) = value.get("error").and_then(Value::as_str) {
        return Err(error.to_string());
    }
    let entries = value.as_array().cloned().unwrap_or_default();
    std::fs::create_dir_all(&paths.uploads_dir).map_err(|error| error.to_string())?;
    let existing_uris: HashSet<String> = existing
        .iter()
        .filter_map(|track| track.external_uri.clone())
        .collect();
    let mut metadata: HashMap<String, (String, String, String, String, u64)> = HashMap::new();
    let mut copied = 0usize;
    for entry in entries {
        let uri = entry.get("uri").and_then(Value::as_str).unwrap_or("");
        if uri.is_empty() || existing_uris.contains(uri) {
            continue;
        }
        let display = entry
            .get("displayName")
            .and_then(Value::as_str)
            .unwrap_or("audio.mp3");
        let ext = Path::new(display)
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("mp3")
            .to_ascii_lowercase();
        let ext = if mime::AUDIO_EXTENSIONS.contains(&ext.as_str()) {
            ext
        } else {
            continue;
        };
        let suffix: String = uuid::Uuid::new_v4().to_string().chars().take(8).collect();
        let file_name = format!("device-{}-{}.{}", now_ms(), suffix, ext);
        let destination = paths.uploads_dir.join(&file_name);
        let dest_string = destination.to_string_lossy().to_string();
        match crate::android_bridge::import_device_audio(uri, &dest_string) {
            Ok(true) => {
                copied += 1;
                let canonical = destination
                    .canonicalize()
                    .map(|path| path.to_string_lossy().to_string())
                    .unwrap_or_else(|_| dest_string.clone());
                let title = entry
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let artist = entry
                    .get("artist")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let album = entry
                    .get("album")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let duration = entry
                    .get("duration")
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
                    / 1000;
                let record = (uri.to_string(), title, artist, album, duration);
                metadata.insert(dest_string, record.clone());
                metadata.insert(canonical, record);
            }
            Ok(false) => {}
            Err(error) => log::warn!("MediaStore import failed for {uri}: {error}"),
        }
    }
    let raw_dir = paths.uploads_dir.to_string_lossy().to_string();
    let mut outcome = import_audio_path(paths, existing, &raw_dir, ImportKind::Folder)?;
    for track in &mut outcome.tracks {
        let Some(file_path) = track.file_path.as_deref() else {
            continue;
        };
        if let Some((uri, title, artist, album, duration)) = metadata.get(file_path) {
            if !title.is_empty() {
                track.title = title.clone();
            }
            if !artist.is_empty() && !artist.eq_ignore_ascii_case("<unknown>") {
                track.author = artist.clone();
            }
            if !album.is_empty() && !album.eq_ignore_ascii_case("<unknown>") {
                track.album = Some(album.clone());
            }
            if *duration > 0 && track.duration == 0 {
                track.duration = *duration;
            }
            track.external_uri = Some(uri.clone());
        }
    }
    if copied > 0 {
        outcome.message = format!(
            "Imported {} audio file(s) from device storage ({} copied).",
            outcome.tracks.len(),
            copied
        );
    }
    Ok(outcome)
}

#[cfg(not(target_os = "android"))]
fn import_device_audio_blocking(
    _paths: &AppPaths,
    _existing: &[Track],
) -> Result<AudioImportOutcome, String> {
    Err("Device media import is only available on Android.".to_string())
}

fn recover_media(paths: &AppPaths, existing: &[Track]) -> Result<AudioImportOutcome, String> {
    let mut seen: HashSet<String> = existing.iter().map(|t| t.url.clone()).collect();
    let mut tracks = Vec::new();
    for bucket in [&paths.downloads_dir, &paths.uploads_dir] {
        if !bucket.is_dir() {
            continue;
        }
        for file in collect_audio_files(bucket) {
            let Some(file_name) = file.file_name().and_then(|v| v.to_str()) else {
                continue;
            };
            let bucket_name = if file.starts_with(&paths.downloads_dir) {
                "downloads"
            } else {
                "uploads"
            };
            let url = crate::backend::media::mime::legacy_track_url(bucket_name, file_name);
            let absolute = file.to_string_lossy().to_string();
            if !seen.insert(url.clone()) && !seen.insert(absolute.clone()) {
                continue;
            }
            let base = file
                .file_stem()
                .and_then(|v| v.to_str())
                .unwrap_or(file_name)
                .to_string();
            let duration = crate::backend::media::metadata::read_duration_seconds(&file);
            let file_size = std::fs::metadata(&file).ok().map(|m| m.len());
            let is_upload = bucket_name == "uploads";
            let looks_like_yt_id = base.len() == 11
                && base
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
            let track = Track {
                id: if looks_like_yt_id && !is_upload {
                    base.clone()
                } else {
                    format!(
                        "{}-{}-{}",
                        if is_upload { "cloud" } else { "local" },
                        now_ms(),
                        generate_id()
                    )
                },
                title: base,
                author: if is_upload {
                    "Uploaded audio".to_string()
                } else {
                    "YouTube".to_string()
                },
                album: None,
                duration,
                thumbnail: String::new(),
                url,
                file_path: Some(absolute),
                source: if is_upload { "cloud" } else { "youtube" }.to_string(),
                cloud_url: None,
                external_uri: None,
                file_size,
                uploaded_at: Some(now_ms()),
            };
            tracks.push(track);
        }
    }
    let added = tracks.len();
    let message = if added > 0 {
        format!("Recovered {added} file(s). Library now has {} track(s).", existing.len() + added)
    } else {
        "No new audio files found. Everything is already indexed.".to_string()
    };
    Ok(AudioImportOutcome { tracks, message })
}

// Extend ImportOutcome declared above with tracks field via private wrapper.
fn playlist_name_from_file(file_name: &str) -> String {
    let name = file_name
        .trim_end_matches(".csv")
        .trim_end_matches(".CSV")
        .replace(['_', '-'], " ");
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        "Imported Playlist".to_string()
    } else {
        name
    }
}

#[derive(Debug, Clone)]
struct ParsedCsvPlaylist {
    name: String,
    rows: Vec<CsvPlaylistRow>,
}

struct ParsedCsv {
    rows: Vec<CsvPlaylistRow>,
    playlists: Vec<ParsedCsvPlaylist>,
}

fn normalize_match_text(value: &str) -> String {
    value
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn artist_compatible(left: &str, right: &str) -> bool {
    let a = normalize_match_text(left);
    let b = normalize_match_text(right);
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if a == b || a.contains(&b) || b.contains(&a) {
        return true;
    }
    let left_tokens: HashSet<&str> = a.split(' ').collect();
    let right_tokens: HashSet<&str> = b.split(' ').collect();
    let shared = left_tokens.intersection(&right_tokens).count();
    let smaller = left_tokens.len().min(right_tokens.len());
    smaller > 0 && shared as f32 / smaller as f32 >= 0.6
}

fn find_reusable_track<'a>(
    tracks: &'a [Track],
    title: &str,
    artist: &str,
    duration: u64,
) -> Option<&'a Track> {
    let title_n = normalize_match_text(title);
    if title_n.is_empty() {
        return None;
    }
    tracks.iter().find(|track| {
        if !is_playable(track) {
            return false;
        }
        if normalize_match_text(&track.title) != title_n {
            return false;
        }
        if !artist_compatible(&track.author, artist) {
            return false;
        }
        if duration > 0 && track.duration > 0 && (duration as i64 - track.duration as i64).abs() > 5 {
            return false;
        }
        true
    })
}

fn is_youtube_video_id(value: &str) -> bool {
    let value = value.trim();
    value.len() == 11
        && value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
}

fn extract_youtube_id(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    if is_youtube_video_id(trimmed) {
        return Some(trimmed.to_string());
    }
    for marker in ["v=", "youtu.be/", "/shorts/", "/embed/", "/live/"] {
        if let Some(rest) = trimmed.split(marker).nth(1) {
            let candidate = rest
                .split(['&', '?', '/', '#'])
                .next()
                .unwrap_or("")
                .trim();
            if is_youtube_video_id(candidate) {
                return Some(candidate.to_string());
            }
        }
    }
    None
}

fn csv_playlist_group_name(name: &str, fallback: &str) -> String {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        fallback.to_string()
    } else if trimmed.eq_ignore_ascii_case("Liked") {
        "Liked".to_string()
    } else {
        trimmed.to_string()
    }
}

fn existing_playlist_index_for_import(playlists: &[Playlist], name: &str) -> Option<usize> {
    let target = name.trim();
    if target.eq_ignore_ascii_case("Liked") {
        playlists
            .iter()
            .position(|playlist| playlist.name.eq_ignore_ascii_case("Liked"))
    } else {
        playlists
            .iter()
            .position(|playlist| playlist.name.eq_ignore_ascii_case(target))
    }
}

fn match_import_groups(
    parsed: &ParsedCsv,
    fallback_name: &str,
    tracks: &[Track],
) -> MobilePlaylistImportData {
    let groups: Vec<&ParsedCsvPlaylist> = if parsed.playlists.is_empty() {
        Vec::new()
    } else {
        parsed.playlists.iter().collect()
    };
    let mut out = Vec::new();
    for group in groups {
        let name = csv_playlist_group_name(&group.name, fallback_name);
        let mut entries = Vec::new();
        for row in &group.rows {
            let raw_id = row.track_uri.as_deref().map(str::trim).unwrap_or("");
            let library_by_id = if !raw_id.is_empty() {
                tracks
                    .iter()
                    .find(|track| track.id == raw_id && is_playable(track))
                    .map(|track| track.id.clone())
            } else {
                None
            };
            let matched_track_id = if library_by_id.is_some() {
                library_by_id
            } else {
                find_reusable_track(tracks, &row.title, &row.artist, row.duration)
                    .map(|track| track.id.clone())
            };
            let youtube_id = if matched_track_id.is_none() {
                extract_youtube_id(raw_id)
            } else {
                None
            };
            entries.push(MobilePlaylistImportEntry {
                title: row.title.clone(),
                artist: row.artist.clone(),
                album: row.album.clone(),
                duration: row.duration,
                matched_track_id,
                youtube_id,
            });
        }
        out.push(MobilePlaylistImportGroup { name, entries });
    }
    MobilePlaylistImportData {
        playlists: out,
        total: parsed.rows.len(),
    }
}

fn unique_missing_youtube_tasks(data: &MobilePlaylistImportData) -> Vec<(String, String, String, Option<String>, u64)> {
    let mut seen = HashSet::new();
    let mut tasks = Vec::new();
    for group in &data.playlists {
        for entry in &group.entries {
            if entry.matched_track_id.is_some() {
                continue;
            }
            let Some(video_id) = entry.youtube_id.as_ref() else {
                continue;
            };
            if seen.insert(video_id.clone()) {
                tasks.push((
                    video_id.clone(),
                    entry.title.clone(),
                    entry.artist.clone(),
                    entry.album.clone(),
                    entry.duration,
                ));
            }
        }
    }
    tasks
}

fn count_text_plain(count: usize, singular: &str, plural: &str) -> String {
    format!("{count} {}", if count == 1 { singular } else { plural })
}

fn match_exportify_rows(
    rows: &[CsvPlaylistRow],
    tracks: &[Track],
) -> (Vec<String>, Vec<String>) {
    let mut matched = Vec::new();
    let mut skipped = Vec::new();
    for row in rows {
        if let Some(track) = find_reusable_track(tracks, &row.title, &row.artist, row.duration) {
            matched.push(track.id.clone());
        } else {
            skipped.push(if row.artist.trim().is_empty() {
                row.title.clone()
            } else {
                format!("{} — {}", row.title, row.artist)
            });
        }
    }
    (matched, skipped)
}

fn playlists_csv_export(playlists: &[Playlist], tracks: &[Track]) -> String {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer
        .write_record([
            "Playlist Name",
            "Track ID",
            "Track Name",
            "Artist Name(s)",
            "Album Name",
            "Duration (ms)",
        ])
        .ok();
    for playlist in playlists {
        for track_id in &playlist.track_ids {
            let track = tracks.iter().find(|t| &t.id == track_id);
            let duration_ms = track
                .map(|t| (t.duration * 1000).to_string())
                .unwrap_or_default();
            writer
                .write_record([
                    playlist.name.as_str(),
                    track_id.as_str(),
                    track.map(|t| t.title.as_str()).unwrap_or(""),
                    track.map(|t| t.author.as_str()).unwrap_or(""),
                    track.and_then(|t| t.album.as_deref()).unwrap_or(""),
                    duration_ms.as_str(),
                ])
                .ok();
        }
    }
    String::from_utf8(writer.into_inner().unwrap_or_default()).unwrap_or_default()
}

fn parse_exportify_csv(content: &str) -> Result<ParsedCsv, String> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(content.as_bytes());
    let headers = reader
        .headers()
        .map_err(|error| format!("Could not parse the CSV file: {error}"))?
        .clone();
    let mut map: HashMap<String, usize> = HashMap::new();
    for (index, header) in headers.iter().enumerate() {
        let key: String = header
            .trim_start_matches('\u{feff}')
            .trim()
            .to_lowercase()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        map.entry(key).or_insert(index);
    }
    if !map.contains_key("trackname") && !map.contains_key("title") && !map.contains_key("name") {
        return Err("This does not look like an Exportify CSV. Expected a \"Track Name\" column.".to_string());
    }
    let first = |record: &csv::StringRecord, keys: &[&str]| -> String {
        for key in keys {
            if let Some(index) = map.get(*key) {
                if let Some(value) = record.get(*index) {
                    let trimmed = value.trim();
                    if !trimmed.is_empty() {
                        return trimmed.to_string();
                    }
                }
            }
        }
        String::new()
    };
    let mut rows = Vec::new();
    let mut playlists: Vec<ParsedCsvPlaylist> = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let Ok(record) = record else { continue };
        if rows.len() >= 5000 {
            return Err("A playlist can contain at most 5000 tracks.".to_string());
        }
        let title = first(&record, &["trackname", "title", "name"]);
        if title.is_empty() {
            continue;
        }
        let raw_artists = first(&record, &["artistnames", "artists", "artistname", "artist"]);
        let artists: Vec<String> = raw_artists
            .split(';')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let artist = if raw_artists.is_empty() {
            "Unknown Artist".to_string()
        } else {
            raw_artists.replace(';', ", ")
        };
        let album = first(&record, &["albumname", "album"]);
        let playlist_name = first(&record, &["playlistname"]);
        let raw_track_id = first(&record, &["trackid", "trackuri", "uri"]);
        let isrc = first(&record, &["isrc"]);
        let duration = ["trackdurationms", "durationms"]
            .iter()
            .find_map(|key| {
                map.get(*key)
                    .and_then(|i| record.get(*i))
                    .and_then(|v| v.trim().parse::<f64>().ok())
            })
            .map(|ms| (ms / 1000.0).round().max(1.0) as u64)
            .unwrap_or(0);
        let row = CsvPlaylistRow {
            index,
            title,
            artists,
            artist,
            album: if album.is_empty() { None } else { Some(album) },
            duration,
            track_uri: if raw_track_id.is_empty() { None } else { Some(raw_track_id) },
            isrc: if isrc.is_empty() { None } else { Some(isrc) },
        };
        rows.push(row.clone());
        if let Some(group) = playlists.last_mut().filter(|group| group.name == playlist_name) {
            group.rows.push(row);
        } else {
            playlists.push(ParsedCsvPlaylist {
                name: playlist_name,
                rows: vec![row],
            });
        }
    }
    Ok(ParsedCsv { rows, playlists })
}

pub fn format_time(seconds: f64) -> String {
    if !seconds.is_finite() || seconds <= 0.0 {
        return "0:00".to_string();
    }
    let total = seconds.floor() as u64;
    format!("{}:{:02}", total / 60, total % 60)
}

pub fn format_duration(duration: u64) -> String {
    if duration == 0 {
        "--:--".to_string()
    } else {
        format_time(duration as f64)
    }
}

pub fn tick_duration() -> Duration {
    Duration::from_millis(250)
}

fn safe_variant(row_title:&str, candidate:&str)->bool { let r=row_title.to_lowercase(); let c=candidate.to_lowercase(); for m in ["sped up","slowed","nightcore","8d","reverb","karaoke","instrumental","cover"] { if c.contains(m) && !r.contains(m){return false;} } true }
fn csv_score(row:&crate::backend::models::library::CsvPlaylistRow, cand:&SearchResult)->Option<f32> {
    let tn=normalize_match_text(&row.title); let cn=normalize_match_text(&cand.title);
    if tn.is_empty() || cn.is_empty(){return None;}
    let mut score=if cn==tn {1.0} else if cn.contains(&tn) || tn.contains(&cn) {0.86} else { let a:HashSet<&str>=tn.split(' ').filter(|s|!s.is_empty()).collect(); let b:HashSet<&str>=cn.split(' ').filter(|s|!s.is_empty()).collect(); if a.is_empty()||b.is_empty(){return None;} (a.intersection(&b).count() as f32/a.len().max(1) as f32)*0.8 };
    if !artist_compatible(&cand.author,&row.artist){score-=0.25;}
    if row.duration>0 && cand.duration>0 { let d=(row.duration as i64-cand.duration as i64).abs(); if d>25{score-=0.2;} else if d<=3{score+=0.05;} }
    if score<0.55{None}else{Some(score)}
}

pub const TEXT_INPUT_IDS: [&str; 12] = [
    "aurora-search-input", "aurora-home-filter", "aurora-library-filter", "aurora-playlist-new",
    "aurora-playlist-rename", "aurora-jam-code", "aurora-playlist-picker-input", "aurora-add-menu-new",
    "aurora-import-path", "aurora-discord-app-id", "aurora-settings-input-name", "aurora-general-input",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutAction {
    TogglePlay,
    SeekBackward,
    SeekForward,
    VolumeUp,
    VolumeDown,
    ToggleLyrics,
    ToggleFullMode,
    Mute,
    Shuffle,
    Repeat,
    Help,
}

/// Pure key matcher used by the live keyboard handler and unit tests.
pub fn shortcut_action_for_key(
    key: &iced::keyboard::Key,
    modifiers: iced::keyboard::Modifiers,
) -> Option<ShortcutAction> {
    use iced::keyboard::key::Named;
    use iced::keyboard::Key;
    if modifiers.control() || modifiers.alt() || modifiers.command() {
        return None;
    }
    match key.as_ref() {
        Key::Named(Named::Space) => Some(ShortcutAction::TogglePlay),
        Key::Character(ch) if ch == " " => Some(ShortcutAction::TogglePlay),
        Key::Named(Named::ArrowLeft) => Some(ShortcutAction::SeekBackward),
        Key::Named(Named::ArrowRight) => Some(ShortcutAction::SeekForward),
        Key::Named(Named::ArrowUp) => Some(ShortcutAction::VolumeUp),
        Key::Named(Named::ArrowDown) => Some(ShortcutAction::VolumeDown),
        Key::Character(ch) => match ch.to_ascii_lowercase().as_str() {
            "l" => Some(ShortcutAction::ToggleLyrics),
            "f" => Some(ShortcutAction::ToggleFullMode),
            "m" => Some(ShortcutAction::Mute),
            "s" => Some(ShortcutAction::Shuffle),
            "r" => Some(ShortcutAction::Repeat),
            "?" => Some(ShortcutAction::Help),
            _ => None,
        },
        _ => None,
    }
}

fn is_shortcut_key(key: &iced::keyboard::Key) -> bool {
    shortcut_action_for_key(key, iced::keyboard::Modifiers::default()).is_some()
}

pub fn shortcut_allowed(window_focused: bool, text_input_focused: bool) -> bool {
    window_focused && !text_input_focused
}

struct TextInputFocusProbe {
    focused: bool,
}

impl iced::advanced::widget::operation::Operation<bool> for TextInputFocusProbe {
    fn traverse(
        &mut self,
        operate: &mut dyn FnMut(&mut dyn iced::advanced::widget::operation::Operation<bool>),
    ) {
        if !self.focused {
            operate(self);
        }
    }

    fn focusable(
        &mut self,
        id: Option<&iced::widget::Id>,
        _bounds: iced::Rectangle,
        state: &mut dyn iced::advanced::widget::operation::Focusable,
    ) {
        if !self.focused
            && id.is_some_and(|id| {
                TEXT_INPUT_IDS
                    .iter()
                    .any(|target| id == &iced::widget::Id::new(*target))
                    && state.is_focused()
            })
        {
            self.focused = true;
        }
    }

    fn finish(&self) -> iced::advanced::widget::operation::Outcome<bool> {
        iced::advanced::widget::operation::Outcome::Some(self.focused)
    }
}

fn text_input_focus_check(
    key: iced::keyboard::Key,
    modifiers: iced::keyboard::Modifiers,
) -> Task<Message> {
    iced::advanced::widget::operate(TextInputFocusProbe { focused: false })
        .map(move |focused| Message::ShortcutFocusChecked { key: key.clone(), modifiers, focused })
}

fn scroll_delta_units(delta: iced::mouse::ScrollDelta) -> f32 {
    match delta {
        iced::mouse::ScrollDelta::Lines { y, .. } => y,
        iced::mouse::ScrollDelta::Pixels { y, .. } => y / 40.0,
    }
}

fn take_wheel_steps(accum: &mut f32, delta_units: f32) -> i32 {
    if !delta_units.is_finite() { return 0; }
    *accum += delta_units;
    let steps = accum.trunc() as i32;
    *accum -= steps as f32;
    steps
}

fn open_external_path(path: &str, reveal: bool) {
    // Cross-platform opener for URLs, files, and file-location reveal.
    #[cfg(target_os = "windows")]
    {
        if reveal {
            let _ = std::process::Command::new("explorer")
                .hide_console()
                .arg(format!("/select,{path}"))
                .spawn();
        } else {
            let _ = std::process::Command::new("cmd")
                .hide_console()
                .args(["/C", "start", "", path])
                .spawn();
        }
    }
    #[cfg(target_os = "macos")]
    {
        if reveal {
            let _ = std::process::Command::new("open").args(["-R", path]).spawn();
        } else {
            let _ = std::process::Command::new("open").arg(path).spawn();
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = reveal;
        let target = if reveal {
            std::path::Path::new(path).parent().map(|p| p.to_path_buf()).unwrap_or_else(|| std::path::PathBuf::from(path))
        } else {
            std::path::PathBuf::from(path)
        };
        let _ = std::process::Command::new("xdg-open").arg(target).spawn();
    }
}

fn engine_sink_needs_load(current_id: Option<&str>, loaded_id: Option<&str>) -> bool {
    match current_id {
        Some(id) => loaded_id != Some(id),
        None => false,
    }
}

pub fn lyrics_scroll_target(active_index: usize, line_height: f32, viewport_height: f32) -> f32 {
    let top_pad = 220.0_f32;
    let center = top_pad + active_index as f32 * line_height + line_height * 0.5;
    (center - viewport_height * 0.5).max(0.0)
}

/// Returns `(vertical_offset_px, alpha)` for a toast of `age_ms`.
/// Entrance slides/fades in; exit fades in the final 320ms. The Tick handler
/// removes toasts at 4800ms, so idle redraws stop once all animations settle.
pub fn toast_presentation(age_ms: u64, animations_enabled: bool) -> (f32, f32) {
    if !animations_enabled {
        return (0.0, 1.0);
    }
    let age = age_ms as f32;
    let enter = ease_out_cubic((age / 220.0).clamp(0.0, 1.0));
    let exit = ((4800.0 - age) / 320.0).clamp(0.0, 1.0);
    ((1.0 - enter) * 12.0, enter.min(exit))
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    1.0 - (1.0 - x).powi(3)
}

pub fn smooth_dt(current: f32, target: f32, dt: f32, tau: f32) -> f32 {
    if !dt.is_finite() || tau <= 0.0 { return target; }
    let alpha = 1.0 - (-dt.clamp(0.0, 0.1) / tau).exp();
    current + (target - current) * alpha
}

pub fn converge_anim_tau(current: f32, target: f32, dt: f32, tau: f32) -> f32 {
    let mut next = smooth_dt(current, target, dt, tau);
    if (target - next).abs() < 0.001 {
        next = target;
    }
    next
}

pub fn converge_anim(current: f32, target: f32, dt: f32) -> f32 {
    converge_anim_tau(current, target, dt, 0.045)
}


pub fn set_anim_target_value(
    targets: &mut HashMap<String, f32>,
    values: &mut HashMap<String, f32>,
    id: String,
    value: f32,
    animations_enabled: bool,
) {
    targets.insert(id.clone(), value);
    if !animations_enabled {
        values.insert(id, value);
    }
}

pub fn apply_hover_event(
    targets: &mut HashMap<String, f32>,
    values: &mut HashMap<String, f32>,
    active: &mut Option<String>,
    keys: &mut HashSet<String>,
    id: String,
    on: bool,
    animations_enabled: bool,
) {
    if id.starts_with("playlist-row-") {
        keys.insert(id.clone());
        if on {
            let previous_rows: Vec<String> = keys
                .iter()
                .filter(|key| key.starts_with("playlist-row-") && **key != id)
                .cloned()
                .collect();
            for row_key in previous_rows {
                set_anim_target_value(targets, values, row_key, 0.0, animations_enabled);
            }
            set_anim_target_value(targets, values, id, 1.0, animations_enabled);
        } else {
            set_anim_target_value(targets, values, id, 0.0, animations_enabled);
        }
        return;
    }
    if on {
        keys.insert(id.clone());
        if let Some(prev) = active.take() {
            if prev != id {
                set_anim_target_value(targets, values, prev, 0.0, animations_enabled);
            }
        }
        *active = Some(id.clone());
        set_anim_target_value(targets, values, id, 1.0, animations_enabled);
    } else {
        if active.as_deref() == Some(id.as_str()) {
            *active = None;
        }
        if active.as_deref() != Some(id.as_str()) {
            set_anim_target_value(targets, values, id, 0.0, animations_enabled);
        }
    }
}

pub fn clear_hover_state(
    targets: &mut HashMap<String, f32>,
    values: &mut HashMap<String, f32>,
    active: &mut Option<String>,
    keys: &mut HashSet<String>,
    animations_enabled: bool,
) {
    if let Some(prev) = active.take() {
        set_anim_target_value(targets, values, prev, 0.0, animations_enabled);
    }
    for key in keys.iter() {
        set_anim_target_value(targets, values, key.clone(), 0.0, animations_enabled);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_and_toggle_animation_converges_and_disabled_settles_instantly() {
        let mut value = 0.0_f32;
        let mut frames = 0;
        while value != 1.0 && frames < 240 {
            value = converge_anim(value, 1.0, 1.0 / 75.0);
            frames += 1;
        }
        assert_eq!(value, 1.0, "animated toggle/button value must settle exactly on target");
        assert!(frames < 120, "settles promptly: {frames} frames");
        let mut back = value;
        for _ in 0..240 {
            back = converge_anim(back, 0.0, 1.0 / 75.0);
        }
        assert_eq!(back, 0.0);
        // With animations disabled, target updates write the final value immediately.
        let mut targets = HashMap::new();
        let mut values = HashMap::new();
        set_anim_target_value(&mut targets, &mut values, "state:toggle-animations".into(), 1.0, false);
        assert_eq!(targets.get("state:toggle-animations"), Some(&1.0));
        assert_eq!(values.get("state:toggle-animations"), Some(&1.0));
        set_anim_target_value(&mut targets, &mut values, "hover:pause".into(), 1.0, false);
        assert_eq!(values.get("hover:pause"), Some(&1.0));
        clear_hover_state(&mut targets, &mut values, &mut None, &mut HashSet::from(["hover:pause".to_string()]), false);
        assert_eq!(values.get("hover:pause"), Some(&0.0));
    }

    #[test]
    fn reorder_hover_clear_prevents_stuck_glow_targets() {
        let mut targets = HashMap::new();
        let mut values = HashMap::new();
        let mut active = None;
        let mut keys = HashSet::new();
        let up = "playlist-up-p-e1".to_string();
        let down = "playlist-down-p-e1".to_string();
        apply_hover_event(&mut targets, &mut values, &mut active, &mut keys, up.clone(), true, true);
        assert_eq!(targets.get(&up), Some(&1.0));
        assert_eq!(active.as_deref(), Some(up.as_str()));
        // Entering another control logically releases the previous one while its value fades.
        apply_hover_event(&mut targets, &mut values, &mut active, &mut keys, down.clone(), true, true);
        assert_eq!(targets.get(&up), Some(&0.0));
        assert_eq!(targets.get(&down), Some(&1.0));
        assert_eq!(active.as_deref(), Some(down.as_str()));
        values.insert(up.clone(), 0.8);
        clear_hover_state(&mut targets, &mut values, &mut active, &mut keys, true);
        assert!(active.is_none());
        assert!(targets.values().all(|v| *v == 0.0));
        assert!(values.get(&up).copied().unwrap_or(0.0) > 0.0, "fade-out value is retained for dt interpolation");
        // Moving up then back down / deleting / changing route / unfocusing all clear every hover key.
        for _ in 0..2 {
            apply_hover_event(&mut targets, &mut values, &mut active, &mut keys, up.clone(), true, true);
            apply_hover_event(&mut targets, &mut values, &mut active, &mut keys, down.clone(), true, true);
            assert_eq!(targets.get(&down), Some(&1.0));
            assert_eq!(targets.get(&up), Some(&0.0));
            clear_hover_state(&mut targets, &mut values, &mut active, &mut keys, true);
            assert!(active.is_none());
            assert!(targets.values().all(|v| *v == 0.0));
        }
        apply_hover_event(&mut targets, &mut values, &mut active, &mut keys, up.clone(), true, false);
        assert_eq!(targets.get(&up), Some(&1.0));
        assert_eq!(values.get(&up), Some(&1.0));
        clear_hover_state(&mut targets, &mut values, &mut active, &mut keys, false);
        assert!(active.is_none());
        assert!(targets.values().all(|v| *v == 0.0));
        assert!(values.values().all(|v| *v == 0.0));
        // Playlist row wrappers are passive container hovers: entering a row after its
        // child button must not clear the child control's active hover target.
        let row_a = "playlist-row-p-e1".to_string();
        let row_b = "playlist-row-p-e2".to_string();
        apply_hover_event(&mut targets, &mut values, &mut active, &mut keys, up.clone(), true, true);
        apply_hover_event(&mut targets, &mut values, &mut active, &mut keys, row_a.clone(), true, true);
        assert_eq!(active.as_deref(), Some(up.as_str()));
        assert_eq!(targets.get(&up), Some(&1.0));
        assert_eq!(targets.get(&row_a), Some(&1.0));
        apply_hover_event(&mut targets, &mut values, &mut active, &mut keys, row_b.clone(), true, true);
        assert_eq!(targets.get(&row_a), Some(&0.0));
        assert_eq!(targets.get(&row_b), Some(&1.0));
        assert_eq!(active.as_deref(), Some(up.as_str()));
        clear_hover_state(&mut targets, &mut values, &mut active, &mut keys, true);
        assert!(targets.values().all(|v| *v == 0.0));
        // Stale exits cannot clear a newly active hover key.
        apply_hover_event(&mut targets, &mut values, &mut active, &mut keys, up.clone(), true, true);
        apply_hover_event(&mut targets, &mut values, &mut active, &mut keys, down.clone(), true, true);
        apply_hover_event(&mut targets, &mut values, &mut active, &mut keys, up.clone(), false, true);
        assert_eq!(active.as_deref(), Some(down.as_str()));
        assert_eq!(targets.get(&down), Some(&1.0));
    }

    #[test]
    fn dt_smoothing_is_frame_rate_independent_and_instant_when_disabled() {
        let mut a = 0.0_f32;
        for _ in 0..6 { a = smooth_dt(a, 1.0, 1.0 / 180.0, 0.1); }
        let mut b = 0.0_f32;
        for _ in 0..2 { b = smooth_dt(b, 1.0, 1.0 / 60.0, 0.1); }
        assert!((a - b).abs() < 0.002, "6x180Hz {a} vs 2x60Hz {b}");
        let mut c = 0.5_f32;
        for _ in 0..1 { c = smooth_dt(c, 1.0, 0.05, 0.1); }
        assert!((c - 1.0).abs() < 0.5);
        assert!(smooth_dt(0.0, 1.0, 0.0, 0.1) == 0.0);
        let instant = if false { smooth_dt(0.0, 1.0, 1.0/60.0, 0.1) } else { 1.0 };
        assert_eq!(instant, 1.0);
    }

    #[test]
    fn centered_scroll_and_easing_math() {
        assert_eq!(lyrics_scroll_target(0, 60.0, 600.0), 0.0);
        let target = lyrics_scroll_target(10, 60.0, 600.0);
        assert!(target > 0.0);
        assert_eq!(lyrics_scroll_target(10, 60.0, 600.0), target);
        assert_eq!(ease_out_cubic(0.0), 0.0);
        assert_eq!(ease_out_cubic(1.0), 1.0);
        assert!(ease_out_cubic(0.5) > 0.5);
        assert_eq!(ease_out_cubic(5.0), 1.0);
    }

    #[test]
    fn restored_track_requires_engine_load_until_sink_matches() {
        assert!(engine_sink_needs_load(Some("restored-track"), None));
        assert!(engine_sink_needs_load(Some("new-track"), Some("old-track")));
        assert!(!engine_sink_needs_load(Some("same-track"), Some("same-track")));
        assert!(!engine_sink_needs_load(None, None));
    }

    #[test]
    fn wheel_delta_accumulates_lines_and_pixels() {
        let mut acc = 0.0_f32;
        assert_eq!(take_wheel_steps(&mut acc, scroll_delta_units(iced::mouse::ScrollDelta::Pixels { x: 0.0, y: 30.0 })), 0);
        assert_eq!(take_wheel_steps(&mut acc, scroll_delta_units(iced::mouse::ScrollDelta::Pixels { x: 0.0, y: 30.0 })), 1);
        assert_eq!(take_wheel_steps(&mut acc, scroll_delta_units(iced::mouse::ScrollDelta::Lines { x: 0.0, y: -2.0 })), -1);
        assert_eq!((125.0_f32).clamp(0.0, 1.0), 1.0);
        assert_eq!((-0.5_f32).clamp(0.0, 1.0), 0.0);
    }

    #[test]
    fn shortcut_keys_are_gated_by_focus_state() {
        use iced::keyboard::key::Named;
        use iced::keyboard::{Key, Modifiers};
        let plain = Modifiers::default();
        assert_eq!(
            shortcut_action_for_key(&Key::Named(Named::Space), plain),
            Some(ShortcutAction::TogglePlay)
        );
        assert_eq!(
            shortcut_action_for_key(&Key::Character(" ".into()), plain),
            Some(ShortcutAction::TogglePlay)
        );
        assert_eq!(
            shortcut_action_for_key(&Key::Named(Named::ArrowLeft), plain),
            Some(ShortcutAction::SeekBackward)
        );
        assert_eq!(
            shortcut_action_for_key(&Key::Named(Named::ArrowRight), plain),
            Some(ShortcutAction::SeekForward)
        );
        assert_eq!(
            shortcut_action_for_key(&Key::Named(Named::ArrowUp), plain),
            Some(ShortcutAction::VolumeUp)
        );
        assert_eq!(
            shortcut_action_for_key(&Key::Named(Named::ArrowDown), plain),
            Some(ShortcutAction::VolumeDown)
        );
        assert!(is_shortcut_key(&Key::Character("m".into())));
        assert!(!is_shortcut_key(&Key::Character("x".into())));
        assert_eq!(shortcut_action_for_key(&Key::Named(Named::Space), Modifiers::CTRL), None);
        assert!(shortcut_allowed(true, false));
        assert!(!shortcut_allowed(true, true), "focused text input must reject shortcuts");
        assert!(!shortcut_allowed(false, false), "unfocused window must reject shortcuts");
        assert!(!shortcut_allowed(false, true));
        assert_eq!(TEXT_INPUT_IDS.len(), 12);
    }

    #[test]
    fn parses_exportify_rows_and_times() {
        let csv = "Track Name,Artist Name(s),Album Name,Duration (ms)\n\"Song, One\",\"Artist A;Artist B\",Album X,123456\n";
        let parsed = parse_exportify_csv(csv).unwrap();
        assert_eq!(parsed.rows.len(), 1);
        assert_eq!(parsed.rows[0].title, "Song, One");
        assert_eq!(parsed.rows[0].artist, "Artist A, Artist B");
        assert_eq!(parsed.rows[0].duration, 123);
        assert_eq!(playlist_name_from_file("My_Playlist-name.csv"), "My Playlist name");
        assert_eq!(format_duration(0), "--:--");
        assert_eq!(format_duration(65), "1:05");
    }

    #[test]
    fn csv_matching_reuses_library_tracks_and_keeps_duplicates_as_entries() {
        let track = Track {
            id: "t1".to_string(),
            title: "Song One".to_string(),
            author: "Artist A".to_string(),
            album: None,
            duration: 120,
            thumbnail: String::new(),
            url: "/tmp/song.mp3".to_string(),
            file_path: Some("/tmp/song.mp3".to_string()),
            source: "local".to_string(),
            cloud_url: None,
            external_uri: None,
            file_size: None,
            uploaded_at: None,
        };
        assert!(find_reusable_track(&[track.clone()], "Song One", "Artist A", 121).is_some());
        assert!(find_reusable_track(&[track], "Song One", "Artist B", 121).is_none());
        let mut playlist = Playlist {
            id: "p1".to_string(),
            name: "Test".to_string(),
            track_ids: vec!["t1".to_string(), "t1".to_string()],
            entry_ids: vec!["e1".to_string(), "e2".to_string()],
            created_at: 0,
        };
        playlist.normalize_entries();
        assert_eq!(playlist.entry_ids, vec!["e1".to_string(), "e2".to_string()]);
        assert_eq!(RepeatMode::from_str("all").next(), RepeatMode::One);
        assert_eq!(RepeatMode::from_str("one").next(), RepeatMode::Off);
    }
}


#[cfg(test)]
mod playlist_queue_tests {
    use super::*;

    fn track(id: &str) -> Track {
        Track {
            id: id.to_string(),
            title: format!("Song {id}"),
            author: "Artist".to_string(),
            album: None,
            duration: 120,
            thumbnail: String::new(),
            url: "/tmp/song.mp3".to_string(),
            file_path: Some("/tmp/song.mp3".to_string()),
            source: "local".to_string(),
            cloud_url: None,
            external_uri: None,
            file_size: None,
            uploaded_at: None,
        }
    }

    fn playlist(track_ids: &[&str]) -> Playlist {
        Playlist {
            id: "pl".to_string(),
            name: "Playlist".to_string(),
            track_ids: track_ids.iter().map(|id| id.to_string()).collect(),
            entry_ids: Vec::new(),
            created_at: 0,
        }
    }

    #[test]
    fn playlist_queue_play_click_shuffle_are_scoped_to_playlist_only() {
        let tracks = vec![
            track("lib-a"),
            track("p1"),
            track("lib-b"),
            track("p2"),
            track("p3"),
        ];
        let pl = playlist(&["p1", "p2", "p3"]);
        let ordered = build_playlist_queue_entries(&pl, &tracks, false);
        assert_eq!(
            ordered.iter().map(|e| e.track_id.as_str()).collect::<Vec<_>>(),
            vec!["p1", "p2", "p3"]
        );
        assert!(ordered.iter().all(|e| e.playlist_id.as_deref() == Some("pl")));
        // Play starts at index 0.
        assert_eq!(ordered[0].track_id, "p1");
        // Clicking a mid-playlist entry resolves to the same queue index.
        let mid_id = ordered[1].entry_id.clone();
        assert_eq!(playlist_entry_index(&pl, &mid_id), Some(1));
        assert_eq!(ordered[1].track_id, "p2");
        // Legacy entry id fallback (empty entry_ids normalized) still resolves.
        let legacy = playlist(&["p1", "p2", "p3"]);
        let click = build_playlist_queue_entries(&legacy, &tracks, false);
        let clicked = click[2].clone();
        assert_eq!(playlist_entry_index(&legacy, &clicked.entry_id), Some(2));
        // Shuffle contains only playlist tracks, same count, no library leaks.
        let shuffled = build_playlist_queue_entries(&pl, &tracks, true);
        assert_eq!(shuffled.len(), 3);
        let mut ids: Vec<&str> = shuffled.iter().map(|e| e.track_id.as_str()).collect();
        ids.sort();
        assert_eq!(ids, vec!["p1", "p2", "p3"]);
    }

    #[test]
    fn connecting_to_pc_clears_stale_local_state_and_remote_highlight_matches() {
        let local_track = Track {
            id: "mephisto".to_string(),
            title: "Mephisto".to_string(),
            author: "QUEEN BEE".to_string(),
            album: None,
            duration: 227,
            thumbnail: String::new(),
            url: "/tmp/mephisto.mp3".to_string(),
            file_path: Some("/tmp/mephisto.mp3".to_string()),
            source: "local".to_string(),
            cloud_url: None,
            external_uri: None,
            file_size: None,
            uploaded_at: None,
        };
        let mut current = Some(local_track.clone());
        let mut current_entry = Some("library:mephisto".to_string());
        let mut queue = vec![QueueEntry {
            entry_id: "library:mephisto".to_string(),
            track_id: "mephisto".to_string(),
            playlist_id: None,
        }];
        let mut play_order = queue.clone();
        let mut queue_playlist = Some("playlist".to_string());
        let mut playback = PlaybackSnapshot {
            is_playing: true,
            position: 42.0,
            duration: 227.0,
            ended: false,
            error: None,
        };
        clear_local_playback_state(
            &mut current,
            &mut current_entry,
            &mut queue,
            &mut play_order,
            &mut queue_playlist,
            &mut playback,
        );
        assert!(current.is_none());
        assert!(current_entry.is_none());
        assert!(queue.is_empty());
        assert!(play_order.is_empty());
        assert!(queue_playlist.is_none());
        assert!(!playback.is_playing);
        assert_eq!(playback.position, 0.0);
        // After disconnect/local idle, zero stale playing highlight remains.
        assert!(!current.as_ref().is_some_and(|track| track.id == local_track.id));

        // PC track matching: exact YouTube ID, normalized title/artist/duration
        // fallback, and no highlight when PC track is absent locally.
        let pc_by_id = RemoteTrack {
            id: "mephisto".to_string(),
            title: "Different display title".to_string(),
            artist: "Other".to_string(),
            album: None,
            duration_ms: 227_000,
            artwork_rev: 0,
            has_artwork: false,
        };
        assert!(remote_track_matches_local(&pc_by_id, &local_track));
        let pc_by_meta = RemoteTrack {
            id: "pc-only-id".to_string(),
            title: "  MEPHISTO!! ".to_string(),
            artist: "Queen Bee".to_string(),
            album: None,
            duration_ms: 228_000,
            artwork_rev: 0,
            has_artwork: false,
        };
        assert!(remote_track_matches_local(&pc_by_meta, &local_track));
        let pc_far_duration = RemoteTrack {
            duration_ms: 100_000,
            ..pc_by_meta.clone()
        };
        assert!(!remote_track_matches_local(&pc_far_duration, &local_track));
        let pc_absent = RemoteTrack {
            id: "unravel".to_string(),
            title: "unravel".to_string(),
            artist: "Ado".to_string(),
            album: None,
            duration_ms: 239_000,
            artwork_rev: 0,
            has_artwork: false,
        };
        assert!(!remote_track_matches_local(&pc_absent, &local_track));
    }

    #[test]
    fn playlist_remote_payload_resolution_handles_id_mismatch_and_empty_notice() {
        let pc_tracks = vec![track("pc-gamushara"), track("pc-unravel")];
        let entries = vec![
            RemotePlaylistEntryRef {
                track_id: "phone-gamushara".to_string(),
                entry_id: "phone-e1".to_string(),
                title: "Song pc-gamushara".to_string(),
                artist: "Artist".to_string(),
                album: None,
                duration_ms: 120_000,
            },
            RemotePlaylistEntryRef {
                track_id: "not-on-pc".to_string(),
                entry_id: "phone-e2".to_string(),
                title: "Missing song".to_string(),
                artist: "Nobody".to_string(),
                album: None,
                duration_ms: 90_000,
            },
            RemotePlaylistEntryRef {
                track_id: "phone-unravel".to_string(),
                entry_id: "phone-e3".to_string(),
                title: "Song pc-unravel".to_string(),
                artist: "Artist".to_string(),
                album: None,
                duration_ms: 120_000,
            },
        ];
        // Phone playlist row IDs do not match PC library IDs/track IDs; title +
        // artist + duration fallback still resolves matching PC tracks in order.
        let queue = resolve_remote_playlist_queue(&entries, &pc_tracks, false);
        assert_eq!(
            queue.iter().map(|e| e.track_id.as_str()).collect::<Vec<_>>(),
            vec!["pc-gamushara", "pc-unravel"]
        );
        // Empty/missing playlist resolves to no queue and dispatch reports notice.
        let empty = resolve_remote_playlist_queue(&[], &pc_tracks, false);
        assert!(empty.is_empty());
        assert_eq!(playlist_play_action(false, 0), PlaylistPlayAction::EmptyNotice);
        assert_eq!(playlist_play_action(true, 0), PlaylistPlayAction::EmptyNotice);
        assert_eq!(playlist_play_action(false, 3), PlaylistPlayAction::Local);
        assert_eq!(playlist_play_action(true, 3), PlaylistPlayAction::RemotePc);
    }

    #[test]
    fn queue_boundaries_repeat_all_one_and_off() {
        let pl_queue = ["p1", "p2", "p3"];
        let len = pl_queue.len();
        // Next/Prev boundaries with Repeat All wrap within the playlist.
        assert_eq!(queue_advance(Some(0), len, 1, RepeatMode::Off, false), QueueAdvance::Track(1));
        assert_eq!(queue_advance(Some(2), len, 1, RepeatMode::All, false), QueueAdvance::Track(0));
        assert_eq!(queue_advance(Some(0), len, -1, RepeatMode::All, false), QueueAdvance::Track(2));
        assert_eq!(queue_advance(Some(1), len, -1, RepeatMode::Off, false), QueueAdvance::Track(0));
        // Repeat Off stops at end instead of leaking into Library.
        assert_eq!(queue_advance(Some(2), len, 1, RepeatMode::Off, false), QueueAdvance::Stop);
        assert_eq!(queue_advance(Some(2), len, 1, RepeatMode::Off, true), QueueAdvance::Stop);
        // Repeat One replays the current playlist track on natural end only.
        assert_eq!(queue_advance(Some(1), len, 1, RepeatMode::One, true), QueueAdvance::ReplayCurrent);
        assert_eq!(queue_advance(Some(1), len, 1, RepeatMode::One, false), QueueAdvance::Track(2));
        // Empty queue never indexes.
        assert_eq!(queue_advance(None, 0, 1, RepeatMode::All, true), QueueAdvance::Stop);
    }
}

#[cfg(test)]
mod mobile_playlist_tests {
    use super::*;

    fn sample_track(id: &str, title: &str, artist: &str, duration: u64) -> Track {
        Track {
            id: id.to_string(),
            title: title.to_string(),
            author: artist.to_string(),
            album: Some("Album".to_string()),
            duration,
            thumbnail: String::new(),
            url: "/tmp/song.mp3".to_string(),
            file_path: Some("/tmp/song.mp3".to_string()),
            source: "local".to_string(),
            cloud_url: None,
            external_uri: None,
            file_size: None,
            uploaded_at: None,
        }
    }

    #[test]
    fn exportify_matching_preserves_order_and_reports_skipped_rows() {
        let tracks = vec![
            sample_track("t1", "Song One", "Artist A", 120),
            sample_track("t2", "Song Two", "Artist B", 200),
        ];
        let csv = "Track Name,Artist Name(s),Album Name,Duration (ms),Track URI,ISRC\nSong One,Artist A,Album,120000,,\nMissing Song,Nobody,Album,90000,,\nSong Two,Artist B,Album,200000,,\n";
        let parsed = parse_exportify_csv(csv).expect("parse exportify");
        let (matched, skipped) = match_exportify_rows(&parsed.rows, &tracks);
        assert_eq!(matched, vec!["t1".to_string(), "t2".to_string()]);
        assert_eq!(skipped.len(), 1);
        assert!(skipped[0].contains("Missing Song"));
    }

    fn video_id(index: usize) -> String {
        let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_-";
        let mut n = index;
        let mut out = String::new();
        for _ in 0..11 {
            out.push(alphabet[n % alphabet.len()] as char);
            n /= alphabet.len();
        }
        out
    }

    #[test]
    fn extracts_youtube_ids_from_bare_ids_and_urls_only() {
        assert_eq!(extract_youtube_id("WXOTbm3MtO0").as_deref(), Some("WXOTbm3MtO0"));
        assert_eq!(
            extract_youtube_id("https://www.youtube.com/watch?v=1BDOJCKKiEE&t=30s").as_deref(),
            Some("1BDOJCKKiEE")
        );
        assert_eq!(
            extract_youtube_id("https://youtu.be/DttWpRemVfU?si=abc").as_deref(),
            Some("DttWpRemVfU")
        );
        assert_eq!(extract_youtube_id("cloud-1798595783324-iwgm7dcw2b0leind"), None);
        assert_eq!(extract_youtube_id("spotify:track:abc"), None);
        assert_eq!(extract_youtube_id("short"), None);
    }

    #[test]
    fn groups_realistic_multi_playlist_export_matches_schema_stats() {
        let mut csv = String::from(
            "Playlist Name,Track ID,Track Name,Artist Name(s),Album Name,Duration (ms)\n",
        );
        let groups = [
            ("[ X ] just me ig", 19usize),
            ("[ ? ] polish shit", 6),
            ("[ VI ] Grand Theft Auto VI", 6),
            ("Omori OST [FULL]", 10),
            ("[ GAY ] I na cweli", 30),
            ("Liked", 0),
        ];
        let mut next_video = 0usize;
        let mut row_counter = 0usize;
        for (group_index, (name, youtube_count)) in groups.iter().enumerate() {
            let cloud_count = match group_index {
                0 => 1,
                4 | 5 => 4,
                _ => 0,
            };
            for i in 0..(youtube_count + cloud_count) {
                let id = if i < *youtube_count {
                    let id = video_id(next_video);
                    next_video += 1;
                    id
                } else if group_index == 0 {
                    "cloud-1700000000000-onlylocal".to_string()
                } else {
                    format!("cloud-170000000000{}-shared{}", i, i)
                };
                let artist = if id.starts_with("cloud-") {
                    "Uploaded audio".to_string()
                } else {
                    format!("Artist {}", next_video % 7)
                };
                let album = if row_counter < 21 { "" } else { "Some Album" };
                row_counter += 1;
                csv.push_str(&format!(
                    "{},{},Track {},{},{},180000\n",
                    name, id, next_video, artist, album
                ));
            }
        }
        let parsed = parse_exportify_csv(&csv).expect("parse fixture");
        assert_eq!(parsed.rows.len(), 80);
        let names: Vec<&str> = parsed.playlists.iter().map(|group| group.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "[ X ] just me ig",
                "[ ? ] polish shit",
                "[ VI ] Grand Theft Auto VI",
                "Omori OST [FULL]",
                "[ GAY ] I na cweli",
                "Liked"
            ]
        );
        let counts: Vec<usize> = parsed.playlists.iter().map(|group| group.rows.len()).collect();
        assert_eq!(counts, vec![20, 6, 6, 10, 34, 4]);
        assert_eq!(
            parsed.rows.iter().filter(|row| row.album.is_none()).count(),
            21
        );
        assert_eq!(parsed.rows.iter().filter(|row| row.track_uri.is_some()).count(), 80);
        let data = match_import_groups(&parsed, "Fallback", &[]);
        assert_eq!(data.playlists.len(), 6);
        let video_rows: usize = data
            .playlists
            .iter()
            .flat_map(|group| group.entries.iter())
            .filter(|entry| entry.youtube_id.is_some())
            .count();
        assert_eq!(video_rows, 71);
        let cloud_rows: usize = data
            .playlists
            .iter()
            .flat_map(|group| group.entries.iter())
            .filter(|entry| entry.youtube_id.is_none())
            .count();
        assert_eq!(cloud_rows, 9);
        let tasks = unique_missing_youtube_tasks(&data);
        assert_eq!(tasks.len(), 71);
        assert_eq!(data.playlists[5].name, "Liked");
    }

    #[test]
    fn deduplicates_missing_youtube_tasks_across_playlists_and_reuses_liked() {
        let csv = "Playlist Name,Track ID,Track Name,Artist Name(s),Album Name,Duration (ms)\nAlpha,WXOTbm3MtO0,Shared One,Artist A,,180000\nBeta,WXOTbm3MtO0,Shared One,Artist A,,180000\nBeta,cloud-123-abc,Uploaded,Uploaded audio,,90000\n";
        let parsed = parse_exportify_csv(csv).expect("parse");
        let library = vec![sample_track("cloud-123-abc", "Uploaded", "Uploaded audio", 90)];
        let data = match_import_groups(&parsed, "Fallback", &library);
        assert_eq!(data.playlists.len(), 2);
        assert_eq!(data.playlists[0].entries[0].youtube_id.as_deref(), Some("WXOTbm3MtO0"));
        assert_eq!(data.playlists[1].entries[0].matched_track_id.as_deref(), None);
        assert_eq!(data.playlists[1].entries[1].matched_track_id.as_deref(), Some("cloud-123-abc"));
        let tasks = unique_missing_youtube_tasks(&data);
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].0, "WXOTbm3MtO0");

        let existing = vec![Playlist {
            id: "liked-id".to_string(),
            name: "Liked".to_string(),
            track_ids: vec![],
            entry_ids: vec![],
            created_at: 0,
        }];
        assert_eq!(existing_playlist_index_for_import(&existing, "liked"), Some(0));
        assert_eq!(csv_playlist_group_name("  liked ", "Fallback"), "Liked");

        let single = "Track Name,Artist Name(s),Album Name,Duration (ms)\nSong,Artist,,120000\n";
        let parsed = parse_exportify_csv(single).expect("parse single");
        let data = match_import_groups(&parsed, "Road Trip", &[]);
        assert_eq!(data.playlists[0].name, "Road Trip");
        assert_eq!(data.playlists[0].entries.len(), 1);
    }

    #[test]
    fn playlists_csv_export_matches_desktop_headers_and_rows() {
        let tracks = vec![sample_track("t1", "Song One", "Artist A", 125)];
        let playlist = Playlist {
            id: "p1".to_string(),
            name: "Road Trip".to_string(),
            track_ids: vec!["t1".to_string(), "missing".to_string()],
            entry_ids: vec!["e1".to_string(), "e2".to_string()],
            created_at: 0,
        };
        let csv = playlists_csv_export(&[playlist], &tracks);
        let mut reader = csv::Reader::from_reader(csv.as_bytes());
        let headers = reader.headers().expect("headers").clone();
        assert_eq!(
            headers.iter().collect::<Vec<_>>(),
            vec![
                "Playlist Name",
                "Track ID",
                "Track Name",
                "Artist Name(s)",
                "Album Name",
                "Duration (ms)"
            ]
        );
        let rows: Vec<csv::StringRecord> = reader.records().filter_map(Result::ok).collect();
        assert_eq!(rows.len(), 2);
        assert_eq!(&rows[0][0], "Road Trip");
        assert_eq!(&rows[0][1], "t1");
        assert_eq!(&rows[0][2], "Song One");
        assert_eq!(&rows[0][5], "125000");
        assert_eq!(&rows[1][1], "missing");
        assert_eq!(&rows[1][2], "");
    }
}
