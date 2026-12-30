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
    Raise,
    Quit,
}

#[cfg(target_os = "android")]
mod android_impl {
    use std::sync::{Arc, Mutex};

    use super::MediaEvent;

    #[derive(Default)]
    struct AndroidState {
        title: String,
        artist: String,
        album: String,
        duration_ms: i64,
        art_path: String,
        accent_color: i32,
        has_metadata: bool,
        playback_state: String,
        position_ms: i64,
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
                    ))
                } else {
                    None
                };
                (changed, payload)
            };
            if !changed {
                return;
            }
            if let Some((title, artist, album, duration_ms, art, accent)) = payload {
                crate::android_bridge::media_update_metadata(
                    &title, &artist, &album, duration_ms, &art, accent,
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
                    ))
                } else {
                    None
                };
                (changed, payload)
            };
            if changed {
                if let Some((title, artist, album, duration_ms, art, accent)) = payload {
                    crate::android_bridge::media_update_metadata(
                        &title, &artist, &album, duration_ms, &art, accent,
                    );
                } else {
                    crate::android_bridge::media_update_artwork("", color);
                }
            }
        }

        pub fn set_playback(&self, playback_state: &str, position_secs: f64) {
            let position_ms = (position_secs.max(0.0) * 1000.0).round() as i64;
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let changed = state.playback_state != playback_state
                || matches!(playback_state, "paused" | "stopped")
                || (playback_state == "playing"
                    && (position_ms - state.position_ms).abs() >= 5000);
            if !changed {
                return;
            }
            state.playback_state = playback_state.to_string();
            state.position_ms = position_ms;
            crate::android_bridge::media_update_playback(playback_state, position_ms);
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
            _ => None,
        }
    }
}

#[cfg(target_os = "android")]
pub use android_impl::MediaControlsHandle;
