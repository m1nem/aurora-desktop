//! Platform media controls (MPRIS/SMTC on desktop, MediaSession on Android).

#[cfg(not(target_os = "android"))]
#[path = "media_controls_desktop.rs"]
mod desktop;
#[cfg(not(target_os = "android"))]
pub use desktop::*;

#[cfg(target_os = "android")]
#[derive(Debug, Clone, PartialEq)]
pub enum MediaEvent {
    Play,
    Pause,
    Toggle,
    Next,
    Previous,
    Stop,
    SeekForward(f64),
    SeekBackward(f64),
    SetPosition(f64),
    SetVolume(f64),
    RemoteVolumeStep(f32),
    Raise,
    Quit,
}

/// Monotonic track-generation gate shared with the Android playback service.
/// Playback position updates carrying an older generation than the track that
/// is currently loaded are dropped, so delayed audio polls from the outgoing
/// track can never overwrite the fresh `0:00` anchor of a new track.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackPlaybackGate {
    pub generation: u64,
    pub state: String,
    pub position_ms: i64,
}

impl Default for TrackPlaybackGate {
    fn default() -> Self {
        Self {
            generation: 0,
            state: "stopped".to_string(),
            position_ms: 0,
        }
    }
}

impl TrackPlaybackGate {
    /// Starts a new track generation and resets transmission position to zero.
    pub fn begin_track(&mut self) -> u64 {
        self.generation = self.generation.saturating_add(1);
        self.state = "loading".to_string();
        self.position_ms = 0;
        self.generation
    }

    /// Returns `true` when the update belongs to the current (or newer)
    /// generation and was applied; returns `false` for stale updates.
    pub fn apply_playback(&mut self, generation: u64, state: &str, position_ms: i64) -> bool {
        if generation < self.generation {
            return false;
        }
        if generation > self.generation {
            self.generation = generation;
        }
        self.state = state.to_string();
        self.position_ms = position_ms.max(0);
        true
    }
}

#[cfg(target_os = "android")]
mod android_impl {
    use std::sync::{Arc, Mutex};

    use super::{MediaEvent, TrackPlaybackGate};

    #[derive(Default)]
    struct AndroidState {
        title: String,
        artist: String,
        album: String,
        duration_ms: i64,
        art_path: String,
        accent_color: i32,
        has_metadata: bool,
        gate: TrackPlaybackGate,
    }

    #[derive(Clone)]
    pub struct MediaControlsHandle {
        state: Arc<Mutex<AndroidState>>,
    }

    impl MediaControlsHandle {
        pub fn spawn(_hwnd: Option<usize>) -> Self {
            Self {
                state: Arc::new(Mutex::new(AndroidState::default())),
            }
        }

        pub fn drain_events(&self) -> Vec<MediaEvent> {
            let mut events = Vec::new();
            for command in crate::android_bridge::media_take_commands() {
                if let Some(event) = parse_command(&command) {
                    events.push(event);
                }
            }
            events
        }

        /// Atomically starts a new track generation: metadata plus a fresh
        /// `0 ms` loading anchor, pushed in one JNI call.
        pub fn begin_track(
            &self,
            title: &str,
            artist: &str,
            album: Option<&str>,
            duration_secs: Option<f64>,
            _cover_url: Option<&str>,
        ) -> u64 {
            let album = album.unwrap_or("");
            let duration_ms = duration_secs
                .filter(|value| *value > 0.0)
                .map(|value| (value * 1000.0).round() as i64)
                .unwrap_or(0);
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let generation = state.gate.begin_track();
            state.title = title.to_string();
            state.artist = artist.to_string();
            state.album = album.to_string();
            state.duration_ms = duration_ms;
            state.has_metadata = true;
            crate::android_bridge::media_update_metadata(
                title,
                artist,
                album,
                duration_ms,
                &state.art_path,
                state.accent_color,
                generation as i64,
            );
            crate::android_bridge::media_update_playback("loading", 0, generation as i64);
            generation
        }

        /// Metadata-only refresh (keeps the current track generation/position).
        pub fn set_metadata(
            &self,
            title: &str,
            artist: &str,
            album: Option<&str>,
            duration_secs: Option<f64>,
            _cover_url: Option<&str>,
        ) {
            let album = album.unwrap_or("");
            let duration_ms = duration_secs
                .filter(|value| *value > 0.0)
                .map(|value| (value * 1000.0).round() as i64)
                .unwrap_or(0);
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if state.has_metadata
                && state.title == title
                && state.artist == artist
                && state.album == album
                && state.duration_ms == duration_ms
            {
                return;
            }
            state.title = title.to_string();
            state.artist = artist.to_string();
            state.album = album.to_string();
            state.duration_ms = duration_ms;
            state.has_metadata = true;
            crate::android_bridge::media_update_metadata(
                title,
                artist,
                album,
                duration_ms,
                &state.art_path,
                state.accent_color,
                state.gate.generation as i64,
            );
        }

        pub fn clear_metadata(&self) {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if !state.has_metadata {
                return;
            }
            state.has_metadata = false;
            state.title.clear();
            state.artist.clear();
            state.album.clear();
            state.duration_ms = 0;
            state.gate.state = "stopped".to_string();
            state.gate.position_ms = 0;
            crate::android_bridge::media_clear_metadata();
        }

        pub fn set_artwork(&self, art_path: Option<&str>) {
            let path = art_path.unwrap_or("").to_string();
            let (changed, payload) = {
                let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
                let changed = state.art_path != path;
                state.art_path = path;
                let payload = if state.has_metadata {
                    Some((
                        state.title.clone(),
                        state.artist.clone(),
                        state.album.clone(),
                        state.duration_ms,
                        state.art_path.clone(),
                        state.accent_color,
                        state.gate.generation,
                    ))
                } else {
                    None
                };
                (changed, payload)
            };
            if !changed {
                return;
            }
            if let Some((title, artist, album, duration_ms, art, accent, generation)) = payload {
                crate::android_bridge::media_update_metadata(
                    &title, &artist, &album, duration_ms, &art, accent, generation as i64,
                );
                crate::android_bridge::media_update_artwork(&art, accent);
            }
        }

        pub fn set_accent(&self, color: i32) {
            let (changed, payload) = {
                let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
                let changed = state.accent_color != color;
                state.accent_color = color;
                let payload = if state.has_metadata && state.art_path.is_empty() {
                    Some((
                        state.title.clone(),
                        state.artist.clone(),
                        state.album.clone(),
                        state.duration_ms,
                        state.art_path.clone(),
                        state.accent_color,
                        state.gate.generation,
                    ))
                } else {
                    None
                };
                (changed, payload)
            };
            if changed {
                if let Some((title, artist, album, duration_ms, art, accent, generation)) = payload {
                    crate::android_bridge::media_update_metadata(
                        &title, &artist, &album, duration_ms, &art, accent, generation as i64,
                    );
                } else {
                    crate::android_bridge::media_update_artwork("", color);
                }
            }
        }

        pub fn set_playback(&self, playback_state: &str, position_secs: f64) {
            let position_ms = (position_secs.max(0.0) * 1000.0).round() as i64;
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let changed = state.gate.state != playback_state
                || matches!(playback_state, "paused" | "stopped" | "loading")
                || (playback_state == "playing"
                    && (position_ms - state.gate.position_ms).abs() >= 5000);
            if !changed {
                return;
            }
            let generation = state.gate.generation;
            state.gate.apply_playback(generation, playback_state, position_ms);
            crate::android_bridge::media_update_playback(
                playback_state,
                position_ms,
                generation as i64,
            );
        }

        /// Forced position push after an explicit seek so Pause/Resume/Seek
        /// never leave the system media card extrapolating from an old anchor.
        pub fn seek(&self, position_secs: f64, playing: bool) {
            let position_ms = (position_secs.max(0.0) * 1000.0).round() as i64;
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let playback_state = if playing { "playing" } else { "paused" };
            let generation = state.gate.generation;
            state.gate.apply_playback(generation, playback_state, position_ms);
            crate::android_bridge::media_update_playback(
                playback_state,
                position_ms,
                generation as i64,
            );
        }

        pub fn set_volume(&self, _volume: f64) {}

        pub fn attach_window(&self, _hwnd: usize) {}

        pub fn shutdown(&self) {
            crate::android_bridge::media_shutdown();
        }
    }

    fn parse_command(command: &str) -> Option<MediaEvent> {
        let (name, value) = command.split_once(':').unwrap_or((command, ""));
        match name {
            "play" => Some(MediaEvent::Play),
            "pause" => Some(MediaEvent::Pause),
            "toggle" => Some(MediaEvent::Toggle),
            "next" => Some(MediaEvent::Next),
            "previous" => Some(MediaEvent::Previous),
            "stop" => Some(MediaEvent::Stop),
            "quit" => Some(MediaEvent::Quit),
            "seek_forward" => Some(MediaEvent::SeekForward(
                value.parse::<f64>().unwrap_or(10.0),
            )),
            "seek_backward" => Some(MediaEvent::SeekBackward(
                value.parse::<f64>().unwrap_or(-10.0),
            )),
            "set_position" => Some(MediaEvent::SetPosition(value.parse::<f64>().ok()?)),
            "set_volume" => Some(MediaEvent::SetVolume(value.parse::<f64>().ok()?)),
            "remote_volume_step" => Some(MediaEvent::RemoteVolumeStep(
                value.parse::<f32>().unwrap_or(0.0).clamp(-1.0, 1.0),
            )),
            _ => None,
        }
    }
}

#[cfg(target_os = "android")]
pub use android_impl::MediaControlsHandle;


#[cfg(test)]
mod track_gate_tests {
    use super::TrackPlaybackGate;

    #[test]
    fn stale_position_updates_from_previous_track_generation_are_dropped() {
        let mut gate = TrackPlaybackGate::default();
        let first = gate.begin_track();
        assert_eq!(first, 1);
        assert_eq!(gate.state, "loading");
        assert_eq!(gate.position_ms, 0);
        assert!(gate.apply_playback(first, "playing", 0));
        assert!(gate.apply_playback(first, "playing", 18_250));
        assert_eq!(gate.position_ms, 18_250);

        // Track switch resets position to 0 and advances generation.
        let second = gate.begin_track();
        assert_eq!(second, 2);
        assert_eq!(gate.position_ms, 0);
        assert_eq!(gate.state, "loading");
        assert!(gate.apply_playback(second, "playing", 0));
        assert_eq!(gate.position_ms, 0);

        // Delayed poll from track 1 arrives after the switch: rejected.
        assert!(!gate.apply_playback(first, "playing", 18_950));
        assert_eq!(gate.position_ms, 0);
        assert_eq!(gate.state, "playing");

        // Fresh updates on track 2 still apply, including pause/seek/resume.
        assert!(gate.apply_playback(second, "paused", 4_100));
        assert_eq!(gate.state, "paused");
        assert_eq!(gate.position_ms, 4_100);
        assert!(gate.apply_playback(second, "playing", 4_100));
        assert!(!gate.apply_playback(0, "playing", 99_000));
        assert_eq!(gate.position_ms, 4_100);
    }
}
