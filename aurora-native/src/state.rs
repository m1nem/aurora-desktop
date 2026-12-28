use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use iced::widget::image::Handle as ImageHandle;
use iced::{Size, Task, window};
use serde::{Deserialize, Serialize};

use crate::backend::audio_engine::{
    AudioEngineState, AudioPlaybackState, audio_get_state, audio_pause, audio_play, audio_resume,
    audio_seek, audio_set_volume, audio_stop,
};
use crate::backend::database::{Db, now_ms};
use crate::backend::media::mime;
use crate::backend::media::storage::resolve_track_path;
use crate::backend::media_controls::{MediaControlsHandle, MediaEvent};
use crate::backend::models::library::{LibraryPayload, Playlist};
use crate::backend::models::track::Track;
use crate::backend::storage::paths::AppPaths;
use crate::theme::{
    Palette, ThemeId, UiMode, blurred_cover,
};

pub const APP_VERSION: &str = "1.6.0";
pub const LOCAL_USER: &str = "native-local";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    Home,
    Search,
    Library,
    Playlists,
    Settings,
}

impl Route {
    pub const ALL: [Route; 5] = [
        Route::Home,
        Route::Search,
        Route::Library,
        Route::Playlists,
        Route::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Route::Home => "Home",
            Route::Search => "Search",
            Route::Library => "Library",
            Route::Playlists => "Playlists",
            Route::Settings => "Settings",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn next(self) -> Self {
        match self {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            RepeatMode::Off => "OFF",
            RepeatMode::All => "ALL",
            RepeatMode::One => "ONE",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NativePrefs {
    pub ui_mode: UiMode,
    pub theme: ThemeId,
    pub volume: f32,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub scan_dir: String,
}

impl Default for NativePrefs {
    fn default() -> Self {
        Self {
            ui_mode: UiMode::Glass,
            theme: ThemeId::Green,
            volume: 0.85,
            shuffle: false,
            repeat: RepeatMode::Off,
            scan_dir: String::new(),
        }
    }
}

impl NativePrefs {
    pub fn load(paths: &AppPaths) -> Self {
        let file = paths.data_dir.join("native-preferences.json");
        std::fs::read_to_string(file)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, paths: &AppPaths) {
        let file = paths.data_dir.join("native-preferences.json");
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(file, json);
        }
    }
}

#[derive(Clone)]
pub struct BootData {
    pub db: Db,
    pub tracks: Vec<Track>,
    pub playlists: Vec<Playlist>,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ScanResult {
    pub tracks: Vec<Track>,
    pub message: String,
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

#[derive(Clone)]
pub enum Message {
    WindowReady(Option<window::Id>),
    WindowDrag,
    WindowMinimize,
    WindowToggleMaximize,
    WindowClose,
    Route(Route),
    SetMode(UiMode),
    SetTheme(ThemeId),
    CycleTheme,
    ToggleMode,
    FilterChanged(String),
    ScanDirChanged(String),
    ScanRequested,
    PlayTrack(String),
    PlayPause,
    Next,
    Previous,
    SeekChanged(f32),
    SeekCommit,
    VolumeChanged(f32),
    ToggleShuffle,
    CycleRepeat,
    Tick,
    AudioStateLoaded(PlaybackSnapshot),
    PlayStarted(Result<f64, String>),
    Seeked(Result<f64, String>),
    Bootstrapped(Box<BootData>),
    Scanned(Result<ScanResult, String>),
    CoverReady(Option<ImageHandle>),
    MediaEvents(Vec<MediaEvent>),
    Error(String),
    ClearError,
}

pub struct App {
    pub window: Option<window::Id>,
    pub prefs: NativePrefs,
    pub route: Route,
    pub paths: AppPaths,
    pub audio: Arc<AudioEngineState>,
    pub media: MediaControlsHandle,
    pub db: Option<Db>,
    pub tracks: Vec<Track>,
    pub playlists: Vec<Playlist>,
    pub filter: String,
    pub queue: Vec<String>,
    pub current_index: Option<usize>,
    pub current: Option<Track>,
    pub playback: PlaybackSnapshot,
    pub pending_seek: Option<f64>,
    pub seeking: bool,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub ended_handled: bool,
    pub state_query_in_flight: bool,
    pub scanning: bool,
    pub status: Option<String>,
    pub cover: Option<ImageHandle>,
    pub cover_track_id: Option<String>,
    pub volume: f32,
    pub booted: bool,
}

impl App {
    pub fn boot() -> (Self, Task<Message>) {
        let paths = match AppPaths::new() {
            Ok(paths) => paths,
            Err(error) => {
                eprintln!("AuroraMP: could not initialise data directory: {error}");
                std::process::exit(1);
            }
        };
        let prefs = NativePrefs::load(&paths);
        let audio = Arc::new(AudioEngineState::new());
        let media = MediaControlsHandle::spawn(None);
        let scan_dir = if prefs.scan_dir.trim().is_empty() {
            dirs::audio_dir()
                .map(|dir| dir.to_string_lossy().to_string())
                .unwrap_or_default()
        } else {
            prefs.scan_dir.clone()
        };

        let app = Self {
            window: None,
            filter: String::new(),
            volume: prefs.volume.clamp(0.0, 1.0),
            shuffle: prefs.shuffle,
            repeat: prefs.repeat,
            prefs: NativePrefs {
                scan_dir: scan_dir.clone(),
                ..prefs
            },
            route: Route::Library,
            audio,
            media,
            db: None,
            tracks: Vec::new(),
            playlists: Vec::new(),
            paths: paths.clone(),
            queue: Vec::new(),
            current_index: None,
            current: None,
            playback: PlaybackSnapshot::default(),
            pending_seek: None,
            seeking: false,
            ended_handled: false,
            state_query_in_flight: false,
            scanning: false,
            status: Some("Loading library...".to_string()),
            cover: None,
            cover_track_id: None,
            booted: false,
        };

        let task = Task::batch([
            window::latest().map(Message::WindowReady),
            Task::perform(bootstrap(paths), |data| {
                Message::Bootstrapped(Box::new(data))
            }),
        ]);
        (app, task)
    }

    pub fn palette(&self) -> Palette {
        Palette::resolve(self.prefs.theme, self.prefs.ui_mode)
    }

    pub fn theme(&self) -> iced::Theme {
        let pal = self.palette();
        iced::Theme::custom(
            format!("Aurora {:?}", self.prefs.theme),
            iced::theme::Palette {
                background: pal.bg,
                text: pal.text,
                primary: pal.accent,
                success: pal.accent,
                warning: iced::Color::from_rgb8(245, 158, 11),
                danger: pal.danger,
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

    fn persist(&self) {
        self.prefs.save(&self.paths);
    }

    fn apply_media(&mut self, event: MediaEvent) -> Task<Message> {
        match event {
            MediaEvent::Play => self.resume_playback(),
            MediaEvent::Pause => self.pause_playback(),
            MediaEvent::Toggle => self.toggle_playback(),
            MediaEvent::Next => self.advance(true),
            MediaEvent::Previous => self.previous_track(),
            MediaEvent::Stop => self.stop_playback(),
            MediaEvent::SeekForward(secs) => self.seek_relative(secs),
            MediaEvent::SeekBackward(secs) => self.seek_relative(secs),
            MediaEvent::SetPosition(secs) => self.seek_absolute(secs),
            MediaEvent::SetVolume(volume) => self.set_volume(volume as f32),
            MediaEvent::Raise => Task::none(),
            MediaEvent::Quit => self.close_window(),
        }
    }

    fn pause_playback(&mut self) -> Task<Message> {
        let state = self.playback.position as f64;
        let _ = audio_pause(&self.audio);
        self.playback.is_playing = false;
        self.media.set_playback("paused", state);
        Task::none()
    }

    fn resume_playback(&mut self) -> Task<Message> {
        if let Some(track) = self.current.clone() {
            if self.playback.ended {
                return self.play_track_by_id(&track.id);
            }
        }
        let _ = audio_resume(&self.audio);
        self.playback.is_playing = true;
        self.media.set_playback("playing", self.playback.position);
        Task::none()
    }

    fn toggle_playback(&mut self) -> Task<Message> {
        if self.current.is_none() {
            let first = self.visible_tracks().into_iter().next().map(|t| t.id.clone());
            if let Some(id) = first {
                return self.play_track_by_id(&id);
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
        let _ = audio_stop(&self.audio);
        self.playback.is_playing = false;
        self.playback.position = 0.0;
        self.playback.ended = false;
        self.media.set_playback("stopped", 0.0);
        Task::none()
    }

    fn seek_relative(&mut self, delta: f64) -> Task<Message> {
        let target = (self.playback.position + delta).max(0.0);
        self.seek_absolute(target)
    }

    fn seek_absolute(&mut self, position: f64) -> Task<Message> {
        let max = if self.playback.duration > 0.0 {
            self.playback.duration
        } else {
            position.max(0.0)
        };
        let target = position.clamp(0.0, max);
        let audio = Arc::clone(&self.audio);
        self.playback.position = target;
        self.pending_seek = None;
        self.seeking = false;
        self.ended_handled = false;
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || audio_seek(&audio, target))
                    .await
                    .unwrap_or_else(|error| Err(error.to_string()))
            },
            |result| match result {
                Ok(landed) => Message::Seeked(Ok(landed)),
                Err(error) => Message::Seeked(Err(error)),
            },
        )
    }

    fn set_volume(&mut self, volume: f32) -> Task<Message> {
        let volume = volume.clamp(0.0, 1.0);
        self.volume = volume;
        self.prefs.volume = volume;
        let _ = audio_set_volume(&self.audio, volume);
        self.media.set_volume(volume as f64);
        self.persist();
        Task::none()
    }

    pub fn visible_tracks(&self) -> Vec<&Track> {
        let needle = self.filter.trim().to_lowercase();
        self.tracks
            .iter()
            .filter(|track| {
                if needle.is_empty() {
                    return true;
                }
                track.title.to_lowercase().contains(&needle)
                    || track.author.to_lowercase().contains(&needle)
                    || track
                        .album
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&needle)
                    || track
                        .file_path
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&needle)
            })
            .collect()
    }

    fn build_queue(&mut self) {
        self.queue = self
            .visible_tracks()
            .into_iter()
            .map(|track| track.id.clone())
            .collect();
        if self.queue.is_empty() {
            self.queue = self.tracks.iter().map(|track| track.id.clone()).collect();
        }
    }

    pub fn play_track_by_id(&mut self, id: &str) -> Task<Message> {
        let Some(track) = self.tracks.iter().find(|track| track.id == id).cloned() else {
            return Task::none();
        };
        let Some(path) = resolve_track_path(&self.paths, &track) else {
            self.status = Some(format!("Audio file missing: {}", track.title));
            return Task::none();
        };

        if self.queue.is_empty() || !self.queue.iter().any(|queued| queued == id) {
            self.build_queue();
        }
        if !self.queue.iter().any(|queued| queued == id) {
            self.build_queue();
        }
        self.current_index = self.queue.iter().position(|queued| queued == id);
        self.current = Some(track.clone());
        self.playback.ended = false;
        self.ended_handled = false;
        self.seeking = false;
        self.pending_seek = None;
        self.status = Some(format!("Playing {} — {}", track.title, track.author));

        self.media.set_metadata(
            &track.title,
            &track.author,
            track.album.as_deref(),
            Some(track.duration as f64),
            None,
        );
        self.media.set_playback("playing", 0.0);

        let audio = Arc::clone(&self.audio);
        let volume = self.volume;
        let path_string = path.to_string_lossy().to_string();
        let duration_hint = if track.duration > 0 {
            Some(track.duration as f64)
        } else {
            None
        };
        let play_task = Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    audio_play(&audio, path_string, Some(volume), duration_hint)
                })
                .await
                .unwrap_or_else(|error| Err(error.to_string()))
            },
            Message::PlayStarted,
        );

        let cover_task = if self.cover_track_id.as_deref() == Some(&track.id) {
            Task::none()
        } else {
            let track_id = track.id.clone();
            let source = path.clone();
            let cache = self.paths.data_dir.join("cover-cache");
            let tint = self.palette().bg;
            Task::perform(
                async move {
                    tokio::task::spawn_blocking(move || {
                        extract_cover(&source, &cache, &track_id)
                            .and_then(|cover| blurred_cover(&cover, tint))
                    })
                    .await
                    .ok()
                    .flatten()
                },
                Message::CoverReady,
            )
        };

        Task::batch([play_task, cover_task])
    }

    fn advance(&mut self, natural_end: bool) -> Task<Message> {
        if self.queue.is_empty() {
            return Task::none();
        }
        if natural_end && self.repeat == RepeatMode::One {
            if let Some(track) = self.current.clone() {
                return self.play_track_by_id(&track.id);
            }
        }
        let len = self.queue.len();
        let current = self.current_index.unwrap_or(0);
        let next_index = if self.shuffle && len > 1 {
            let mut next = current;
            while next == current {
                let seed = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.subsec_nanos() as usize)
                    .unwrap_or(0);
                next = (seed + self.queue.len()) % len;
            }
            next
        } else if current + 1 < len {
            current + 1
        } else if self.repeat == RepeatMode::All {
            0
        } else {
            self.playback.is_playing = false;
            self.media.set_playback("stopped", 0.0);
            return Task::none();
        };
        let Some(id) = self.queue.get(next_index).cloned() else {
            return Task::none();
        };
        self.play_track_by_id(&id)
    }

    fn previous_track(&mut self) -> Task<Message> {
        if self.playback.position > 3.0 {
            return self.seek_absolute(0.0);
        }
        if self.queue.is_empty() {
            return Task::none();
        }
        let current = self.current_index.unwrap_or(0);
        let prev = if current > 0 {
            current - 1
        } else if self.repeat == RepeatMode::All {
            self.queue.len() - 1
        } else {
            0
        };
        if let Some(id) = self.queue.get(prev).cloned() {
            self.play_track_by_id(&id)
        } else {
            Task::none()
        }
    }

    fn close_window(&mut self) -> Task<Message> {
        self.media.shutdown();
        if let Some(id) = self.window {
            window::close(id)
        } else {
            Task::none()
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::WindowReady(id) => {
                self.window = id;
                Task::none()
            }
            Message::WindowDrag => self
                .window
                .map(window::drag)
                .unwrap_or_else(Task::none),
            Message::WindowMinimize => self
                .window
                .map(|id| window::minimize(id, true))
                .unwrap_or_else(Task::none),
            Message::WindowToggleMaximize => self
                .window
                .map(window::toggle_maximize)
                .unwrap_or_else(Task::none),
            Message::WindowClose => self.close_window(),
            Message::Route(route) => {
                self.route = route;
                Task::none()
            }
            Message::SetMode(mode) => {
                self.prefs.ui_mode = mode;
                self.persist();
                Task::none()
            }
            Message::ToggleMode => {
                self.prefs.ui_mode = match self.prefs.ui_mode {
                    UiMode::Glass => UiMode::Terminal,
                    UiMode::Terminal => UiMode::Glass,
                };
                self.persist();
                Task::none()
            }
            Message::SetTheme(theme) => {
                self.prefs.theme = theme;
                self.persist();
                Task::none()
            }
            Message::CycleTheme => {
                self.prefs.theme = self.prefs.theme.next();
                self.persist();
                Task::none()
            }
            Message::FilterChanged(value) => {
                self.filter = value;
                self.build_queue();
                Task::none()
            }
            Message::ScanDirChanged(value) => {
                self.prefs.scan_dir = value;
                self.persist();
                Task::none()
            }
            Message::ScanRequested => {
                if self.scanning {
                    return Task::none();
                }
                self.scanning = true;
                self.status = Some("Scanning audio files...".to_string());
                let dirs_to_scan = scan_roots(&self.paths, &self.prefs.scan_dir);
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || scan_folder(&dirs_to_scan))
                            .await
                            .map_err(|error| error.to_string())
                    },
                    |result| Message::Scanned(result),
                )
            }
            Message::PlayTrack(id) => self.play_track_by_id(&id),
            Message::PlayPause => self.toggle_playback(),
            Message::Next => self.advance(false),
            Message::Previous => self.previous_track(),
            Message::SeekChanged(position) => {
                self.seeking = true;
                self.pending_seek = Some(position as f64);
                self.playback.position = position as f64;
                Task::none()
            }
            Message::SeekCommit => {
                if let Some(position) = self.pending_seek.take() {
                    return self.seek_absolute(position as f64);
                }
                self.seeking = false;
                Task::none()
            }
            Message::VolumeChanged(volume) => self.set_volume(volume),
            Message::ToggleShuffle => {
                self.shuffle = !self.shuffle;
                self.prefs.shuffle = self.shuffle;
                self.persist();
                Task::none()
            }
            Message::CycleRepeat => {
                self.repeat = self.repeat.next();
                self.prefs.repeat = self.repeat;
                self.persist();
                Task::none()
            }
            Message::Tick => {
                let events = self.media.drain_events();
                let mut tasks = Vec::new();
                for event in events {
                    tasks.push(self.apply_media(event));
                }
                if !self.state_query_in_flight && self.current.is_some() {
                    self.state_query_in_flight = true;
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
                            Err(error) => Message::Error(error),
                        },
                    ));
                }
                Task::batch(tasks)
            }
            Message::AudioStateLoaded(snapshot) => {
                self.state_query_in_flight = false;
                if snapshot.duration > 0.0 {
                    self.playback.duration = snapshot.duration;
                }
                if snapshot.position > 0.0 || self.seeking {
                    if !self.seeking {
                        self.playback.position = snapshot.position;
                    }
                }
                self.playback.is_playing = snapshot.is_playing;
                if snapshot.ended && !snapshot.is_playing {
                    self.playback.ended = true;
                    self.playback.position = self.playback.duration;
                }
                if let Some(error) = snapshot.error {
                    self.playback.is_playing = false;
                    self.status = Some(format!("Playback error: {error}"));
                }
                if self.playback.ended && !self.ended_handled {
                    self.ended_handled = true;
                    return self.advance(true);
                }
                Task::none()
            }
            Message::PlayStarted(result) => match result {
                Ok(duration) => {
                    self.playback.is_playing = true;
                    self.playback.ended = false;
                    self.ended_handled = false;
                    if duration > 0.0 {
                        self.playback.duration = duration;
                    }
                    Task::none()
                }
                Err(error) => {
                    self.playback.is_playing = false;
                    self.status = Some(format!("Playback error: {error}"));
                    Task::none()
                }
            },
            Message::Seeked(result) => {
                match result {
                    Ok(position) => {
                        self.playback.position = position;
                        self.seeking = false;
                    }
                    Err(error) => {
                        self.seeking = false;
                        self.status = Some(format!("Seek error: {error}"));
                    }
                }
                Task::none()
            }
            Message::Bootstrapped(data) => {
                let data = *data;
                self.db = Some(data.db);
                self.tracks = data.tracks;
                self.playlists = data.playlists;
                self.booted = true;
                if let Some(error) = data.error {
                    self.status = Some(error);
                } else {
                    self.status = Some(format!("Library ready: {} tracks", self.tracks.len()));
                }
                self.build_queue();
                Task::none()
            }
            Message::Scanned(result) => {
                self.scanning = false;
                match result {
                    Ok(scan) => {
                        let existing: HashMap<String, Track> = self
                            .tracks
                            .iter()
                            .cloned()
                            .map(|track| (track.id.clone(), track))
                            .collect();
                        let mut merged = existing;
                        for track in scan.tracks {
                            merged.insert(track.id.clone(), track);
                        }
                        let mut tracks: Vec<Track> = merged.into_values().collect();
                        tracks.sort_by(|a, b| {
                            a.title
                                .to_lowercase()
                                .cmp(&b.title.to_lowercase())
                                .then_with(|| a.author.cmp(&b.author))
                        });
                        self.tracks = tracks;
                        self.status = Some(scan.message);
                        self.build_queue();
                        self.persist_library()
                    }
                    Err(error) => {
                        self.status = Some(format!("Scan failed: {error}"));
                        Task::none()
                    }
                }
            }
            Message::CoverReady(handle) => {
                self.cover = handle;
                if let Some(track) = &self.current {
                    self.cover_track_id = Some(track.id.clone());
                }
                Task::none()
            }
            Message::MediaEvents(events) => {
                let mut tasks = Vec::new();
                for event in events {
                    tasks.push(self.apply_media(event));
                }
                Task::batch(tasks)
            }
            Message::Error(error) => {
                if !error.is_empty() {
                    self.status = Some(error);
                }
                Task::none()
            }
            Message::ClearError => {
                self.status = None;
                Task::none()
            }
        }
    }

    fn persist_library(&self) -> Task<Message> {
        let Some(db) = self.db.clone() else {
            return Task::none();
        };
        let tracks = self.tracks.clone();
        let playlists = self.playlists.clone();
        let updated = now_ms();
        Task::perform(
            async move {
                db.save_library(LOCAL_USER, &tracks, &playlists, updated)
                    .await
                    .map_err(|error| error.to_string())
            },
            |result| match result {
                Ok(()) => Message::Error(String::new()),
                Err(error) => Message::Error(error),
            },
        )
    }
}

pub fn scan_roots(paths: &AppPaths, scan_dir: &str) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let custom = scan_dir.trim();
    if !custom.is_empty() {
        roots.push(PathBuf::from(custom));
    } else if let Some(music) = dirs::audio_dir() {
        roots.push(music);
    }
    roots.push(paths.downloads_dir.clone());
    roots.push(paths.uploads_dir.clone());
    let mut seen = HashSet::new();
    roots
        .into_iter()
        .filter(|path| path.is_dir() && seen.insert(path.clone()))
        .collect()
}

pub fn scan_folder(roots: &[PathBuf]) -> ScanResult {
    let mut tracks: Vec<Track> = Vec::new();
    let mut seen_paths: HashSet<PathBuf> = HashSet::new();
    for root in roots {
        for entry in walkdir::WalkDir::new(root)
            .max_depth(5)
            .follow_links(false)
            .into_iter()
            .filter_map(Result::ok)
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            if !mime::is_audio_file(path) {
                continue;
            }
            let Ok(canonical) = path.canonicalize() else {
                continue;
            };
            if !seen_paths.insert(canonical.clone()) {
                continue;
            }
            if let Some(track) = track_from_path(&canonical) {
                tracks.push(track);
            }
        }
    }
    tracks.sort_by(|a, b| {
        a.title
            .to_lowercase()
            .cmp(&b.title.to_lowercase())
            .then_with(|| a.author.cmp(&b.author))
    });
    let message = format!(
        "Scanned {} folder(s): {} tracks found",
        roots.len(),
        tracks.len()
    );
    ScanResult { tracks, message }
}

fn track_from_path(path: &Path) -> Option<Track> {
    use lofty::file::{AudioFile, TaggedFileExt};
    use lofty::tag::Accessor;

    let metadata = std::fs::metadata(path).ok();
    let file_stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("Unknown")
        .to_string();
    let mut title = file_stem.clone();
    let mut author = "Unknown Artist".to_string();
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
            album = tag
                .album()
                .filter(|v| !v.trim().is_empty())
                .map(|v| v.to_string());
        }
    }

    let id = stable_track_id(path);
    let file_path = path.to_string_lossy().to_string();
    Some(Track {
        id,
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

fn stable_track_id(path: &Path) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(path.to_string_lossy().as_bytes());
    let digest = hasher.finalize();
    format!("local-{}", hex::encode(&digest[..10]))
}

fn extract_cover(source: &Path, cache_dir: &Path, track_id: &str) -> Option<PathBuf> {
    let tagged = lofty::probe::read_from_path(source).ok()?;
    use lofty::file::TaggedFileExt;
    let picture = tagged.tags().first()?.pictures().first()?;
    let data = picture.data();
    if data.is_empty() {
        return None;
    }
    std::fs::create_dir_all(cache_dir).ok()?;
    let extension = match picture.mime_type().map(|mime| mime.as_str()) {
        Some("image/png") => "png",
        Some("image/webp") => "webp",
        _ => "jpg",
    };
    let target = cache_dir.join(format!("{track_id}.{extension}"));
    if !target.is_file() {
        crate::backend::storage::write_private(&target, data).ok()?;
    }
    Some(target)
}

async fn bootstrap(paths: AppPaths) -> BootData {
    let db = match Db::connect(&paths.db_file).await {
        Ok(db) => db,
        Err(error) => {
            let empty = Db::connect(&paths.data_dir.join("native-fallback.db"))
                .await
                .ok();
            let tracks = Vec::new();
            return BootData {
                db: match empty {
                    Some(fallback) => fallback,
                    None => {
                        eprintln!("AuroraMP: database unavailable: {error}");
                        std::process::exit(1);
                    }
                },
                tracks,
                playlists: Vec::new(),
                error: Some(format!("Database error: {error}")),
            };
        }
    };

    // The native library uses a reserved local user row so the existing
    // SQLite schema (with its libraries -> users foreign key) stays untouched.
    let now = now_ms();
    if let Err(error) = sqlx::query(
        "INSERT OR IGNORE INTO users (id, email, username, password_hash, created_at, updated_at, preferences) VALUES (?, ?, ?, ?, ?, ?, '{}')",
    )
    .bind(LOCAL_USER)
    .bind("native-local@aurora.local")
    .bind("native-local")
    .bind("!")
    .bind(now)
    .bind(now)
    .execute(&db.pool)
    .await
    {
        eprintln!("AuroraMP: could not ensure native local user: {error}");
    }

    let existing: LibraryPayload = db
        .get_library(LOCAL_USER)
        .await
        .unwrap_or_else(|_| LibraryPayload {
            tracks: Vec::new(),
            playlists: Vec::new(),
            updated_at: 0,
        });

    let scan_dir = NativePrefs::load(&paths).scan_dir;
    let roots = scan_roots(&paths, &scan_dir);
    let scanned = tokio::task::spawn_blocking(move || scan_folder(&roots))
        .await
        .map(|result| result.tracks)
        .unwrap_or_default();

    let mut merged: HashMap<String, Track> = existing
        .tracks
        .iter()
        .cloned()
        .map(|track| (track.id.clone(), track))
        .collect();
    for track in scanned {
        merged.insert(track.id.clone(), track);
    }
    let mut tracks: Vec<Track> = merged.into_values().collect();
    tracks.sort_by(|a, b| {
        a.title
            .to_lowercase()
            .cmp(&b.title.to_lowercase())
            .then_with(|| a.author.cmp(&b.author))
    });

    let playlists = existing.playlists;
    let error = if tracks.is_empty() {
        Some("No audio files found. Set a folder and press Scan.".to_string())
    } else {
        None
    };

    if let Err(save_error) = db
        .save_library(LOCAL_USER, &tracks, &playlists, now_ms())
        .await
    {
        eprintln!("AuroraMP: could not persist library: {save_error}");
    }

    BootData {
        db,
        tracks,
        playlists,
        error,
    }
}

pub fn format_time(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return "0:00".to_string();
    }
    let total = seconds.floor() as u64;
    let minutes = total / 60;
    let secs = total % 60;
    format!("{minutes}:{secs:02}")
}

pub fn app_size() -> Size {
    Size::new(1280.0, 860.0)
}

pub fn tick_duration() -> Duration {
    Duration::from_millis(250)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_track_times() {
        assert_eq!(format_time(0.0), "0:00");
        assert_eq!(format_time(65.9), "1:05");
        assert_eq!(format_time(-4.0), "0:00");
        assert_eq!(format_time(f64::NAN), "0:00");
    }

    #[test]
    fn tracks_from_synthetic_wav_get_stable_ids_and_duration() {
        use std::io::Write;
        let root = std::env::temp_dir().join(format!(
            "aurora-native-scan-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("Tone.wav");
        let sample_rate = 44_100u32;
        let channels = 2u16;
        let bits = 16u16;
        let data_size = sample_rate * u32::from(channels) * u32::from(bits / 8);
        let mut file = std::fs::File::create(&path).unwrap();
        file.write_all(b"RIFF").unwrap();
        file.write_all(&(36 + data_size).to_le_bytes()).unwrap();
        file.write_all(b"WAVEfmt ").unwrap();
        file.write_all(&16u32.to_le_bytes()).unwrap();
        file.write_all(&1u16.to_le_bytes()).unwrap();
        file.write_all(&channels.to_le_bytes()).unwrap();
        file.write_all(&sample_rate.to_le_bytes()).unwrap();
        file.write_all(&(sample_rate * 4).to_le_bytes()).unwrap();
        file.write_all(&4u16.to_le_bytes()).unwrap();
        file.write_all(&bits.to_le_bytes()).unwrap();
        file.write_all(b"data").unwrap();
        file.write_all(&data_size.to_le_bytes()).unwrap();
        file.write_all(&vec![0u8; data_size as usize]).unwrap();

        let result = scan_folder(&[root.clone()]);
        assert_eq!(result.tracks.len(), 1);
        assert_eq!(result.tracks[0].title, "Tone");
        assert_eq!(result.tracks[0].duration, 1);
        assert!(result.tracks[0].id.starts_with("local-"));
        let again = scan_folder(&[root.clone()]);
        assert_eq!(result.tracks[0].id, again.tracks[0].id);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn preferences_round_trip_through_disk() {
        let root = std::env::temp_dir().join(format!(
            "aurora-native-prefs-{}",
            uuid::Uuid::new_v4()
        ));
        let paths = AppPaths::from_root(root.clone()).unwrap();
        let mut prefs = NativePrefs::default();
        prefs.theme = ThemeId::Violet;
        prefs.ui_mode = UiMode::Terminal;
        prefs.repeat = RepeatMode::All;
        prefs.volume = 0.42;
        prefs.save(&paths);
        let loaded = NativePrefs::load(&paths);
        assert_eq!(loaded.theme, ThemeId::Violet);
        assert_eq!(loaded.ui_mode, UiMode::Terminal);
        assert_eq!(loaded.repeat, RepeatMode::All);
        assert!((loaded.volume - 0.42).abs() < 0.001);
        std::fs::remove_dir_all(root).unwrap();
    }
}
