use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::theme::{ThemeId, UiMode, is_hex_color};

pub const DEFAULT_DISCORD_APP_ID: &str = "1548485673789423636";
pub const EQUALIZER_BANDS: [(&str, f32); 10] = [
    ("31 Hz", 31.25),
    ("62 Hz", 62.5),
    ("125 Hz", 125.0),
    ("250 Hz", 250.0),
    ("500 Hz", 500.0),
    ("1 kHz", 1000.0),
    ("2 kHz", 2000.0),
    ("4 kHz", 4000.0),
    ("8 kHz", 8000.0),
    ("16 kHz", 16000.0),
];
pub const FLAT_EQUALIZER_GAINS: [f32; 10] = [0.0; 10];
pub const EQUALIZER_PRESETS: [(&str, &str, [f32; 10]); 14] = [
    ("flat", "Flat", [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("bass-boost", "Bass Boost", [4.0, 3.5, 2.5, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("deep-bass", "Deep Bass", [5.0, 4.5, 3.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("electronic", "Electronic", [3.0, 2.0, 0.0, -1.0, 0.0, 1.0, 2.0, 2.0, 1.5, 1.0]),
    ("hip-hop", "Hip-Hop", [4.0, 3.5, 2.0, 0.0, -0.5, 0.0, 1.0, 1.5, 1.0, 0.5]),
    ("rock", "Rock", [3.0, 2.0, 0.0, -1.0, 0.0, 1.0, 2.0, 3.0, 2.0, 1.0]),
    ("metal", "Metal", [2.0, 1.0, 0.0, 1.0, -1.0, 1.0, 2.5, 3.0, 2.0, 1.0]),
    ("pop", "Pop", [1.5, 2.0, 1.0, 0.0, -0.5, 0.0, 1.0, 1.5, 2.0, 1.5]),
    ("vocal-clarity", "Vocal Clarity", [-1.0, -0.5, 0.0, 1.0, 1.5, 2.0, 2.5, 2.0, 1.0, 0.0]),
    ("acoustic", "Acoustic", [2.0, 1.0, 0.0, -1.0, 0.0, 1.0, 2.0, 2.0, 1.0, 0.5]),
    ("classical", "Classical", [2.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 2.0, 2.0]),
    ("jazz", "Jazz", [2.0, 1.0, 0.0, 1.0, -1.0, -0.5, 0.0, 1.0, 2.0, 2.0]),
    ("podcast", "Podcast", [-2.0, -1.0, 0.0, 1.0, 2.0, 2.5, 2.0, 1.0, 0.0, -1.0]),
    ("night-listening", "Night Listening", [2.0, 1.0, 0.0, 0.5, 1.0, 1.0, 0.5, 0.0, -1.0, -2.0]),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginPrefs {
    #[serde(default = "default_true")]
    pub lyrics_overlay: bool,
    #[serde(default)]
    pub equalizer: bool,
    #[serde(default, rename = "ytdlp")]
    pub yt_dlp: bool,
}

fn default_true() -> bool {
    true
}

impl Default for PluginPrefs {
    fn default() -> Self {
        Self {
            lyrics_overlay: true,
            equalizer: false,
            yt_dlp: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerCustomization {
    pub background: String,
    pub accent_color: String,
    pub font_size: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    #[serde(default = "default_true")]
    pub discord_enabled: bool,
    #[serde(default = "default_discord_mode")]
    pub discord_mode: String,
    #[serde(default = "default_discord_app_id")]
    pub discord_custom_app_id: String,
    #[serde(default = "default_discord_app_id")]
    pub discord_app_id: String,
    #[serde(default)]
    pub theme: ThemeId,
    #[serde(default)]
    pub plugins: PluginPrefs,
    #[serde(default)]
    pub community_plugins: HashMap<String, bool>,
    #[serde(default)]
    pub custom_css: String,
    #[serde(default = "default_customization")]
    pub player_customization: PlayerCustomization,
    #[serde(default)]
    pub ui_mode: UiMode,
    #[serde(default = "default_true")]
    pub glass_effects: bool,
    #[serde(default = "default_true")]
    pub animations_enabled: bool,
    #[serde(default)]
    pub profile_hydrated_user_id: Option<String>,
    #[serde(default)]
    pub audio_output_device_id: Option<String>,
    #[serde(default)]
    pub audio_output_device_name: Option<String>,
    #[serde(default)]
    pub equalizer_enabled: bool,
    #[serde(default = "default_eq_gains")]
    pub equalizer_gains: Vec<f32>,
    #[serde(default = "default_eq_preset")]
    pub equalizer_preset: String,
    #[serde(default)]
    pub volume_normalization_enabled: bool,
    #[serde(default = "default_true")]
    pub visualization_enabled: bool,
    #[serde(default = "default_titlebar")]
    pub title_bar_mode: String,
    #[serde(default = "default_lyrics_mode")]
    pub lyrics_display_mode: String,
    #[serde(default)]
    pub onboarding_completed: bool,
    #[serde(default)]
    pub last_seen_version: Option<String>,
    #[serde(default)]
    pub remote_pc_address: String,
    /// Legacy PIN/token field kept only so old saved config files still parse;
    /// LAN PC Remote no longer uses PIN authentication.
    #[serde(default)]
    pub remote_pc_token: String,
    #[serde(default)]
    pub remote_pc_hostname: String,
    #[serde(default = "default_true")]
    pub save_album_cover_cache: bool,
}

fn default_discord_mode() -> String {
    "default".to_string()
}
fn default_discord_app_id() -> String {
    DEFAULT_DISCORD_APP_ID.to_string()
}
fn default_eq_gains() -> Vec<f32> {
    FLAT_EQUALIZER_GAINS.to_vec()
}
fn default_eq_preset() -> String {
    "flat".to_string()
}
fn default_titlebar() -> String {
    "custom".to_string()
}
fn default_lyrics_mode() -> String {
    "original".to_string()
}
fn default_customization() -> PlayerCustomization {
    PlayerCustomization {
        background: "#0a0e0a".to_string(),
        accent_color: "#22c55e".to_string(),
        font_size: 16,
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            discord_enabled: true,
            discord_mode: default_discord_mode(),
            discord_custom_app_id: default_discord_app_id(),
            discord_app_id: default_discord_app_id(),
            theme: ThemeId::Green,
            plugins: PluginPrefs::default(),
            community_plugins: HashMap::new(),
            custom_css: String::new(),
            player_customization: default_customization(),
            ui_mode: UiMode::Glass,
            glass_effects: true,
            animations_enabled: true,
            profile_hydrated_user_id: None,
            audio_output_device_id: None,
            audio_output_device_name: None,
            equalizer_enabled: false,
            equalizer_gains: default_eq_gains(),
            equalizer_preset: default_eq_preset(),
            volume_normalization_enabled: false,
            visualization_enabled: true,
            title_bar_mode: default_titlebar(),
            lyrics_display_mode: default_lyrics_mode(),
            onboarding_completed: false,
            last_seen_version: None,
            remote_pc_address: String::new(),
            remote_pc_token: String::new(),
            remote_pc_hostname: String::new(),
            save_album_cover_cache: true,
        }
    }
}

impl AppSettings {
    pub fn onboarding_open(&self) -> bool {
        !self.onboarding_completed
    }

    pub fn apply_theme(&mut self, theme: ThemeId) {
        let previous_size = self.player_customization.font_size;
        let preset = theme.preset();
        self.theme = theme;
        self.player_customization = PlayerCustomization {
            background: preset.background.to_string(),
            accent_color: preset.accent.to_string(),
            font_size: previous_size,
        };
    }

    pub fn set_ui_mode(&mut self, mode: UiMode) {
        self.ui_mode = mode;
    }

    pub fn normalize(&mut self) {
        self.theme = ThemeId::from_name(match self.theme {
            ThemeId::Green => "green",
            ThemeId::Cool => "cool",
            ThemeId::Amber => "amber",
            ThemeId::Crimson => "crimson",
            ThemeId::Violet => "violet",
            ThemeId::Paper => "paper",
        });
        if !is_hex_color(&self.player_customization.background) {
            self.player_customization.background = self.theme.preset().background.to_string();
        }
        if !is_hex_color(&self.player_customization.accent_color) {
            self.player_customization.accent_color = self.theme.preset().accent.to_string();
        }
        self.player_customization.font_size = self.player_customization.font_size.clamp(12, 20);
        if self.equalizer_gains.len() != 10 {
            self.equalizer_gains = FLAT_EQUALIZER_GAINS.to_vec();
        }
        for gain in &mut self.equalizer_gains {
            if !gain.is_finite() {
                *gain = 0.0;
            }
            *gain = gain.clamp(-12.0, 12.0);
        }
        if self.title_bar_mode != "native" {
            self.title_bar_mode = "custom".to_string();
        }
        if self.lyrics_display_mode != "romanized" {
            self.lyrics_display_mode = "original".to_string();
        }
        if self.discord_mode != "custom" {
            self.discord_mode = "default".to_string();
        }
        self.custom_css = self.custom_css.replace('\0', "");
        self.custom_css = self.custom_css.chars().take(50_000).collect();
    }

    pub fn selected_preset_name(&self) -> String {
        if self.equalizer_preset == "custom" {
            return "Custom".to_string();
        }
        EQUALIZER_PRESETS
            .iter()
            .find(|(id, _, _)| *id == self.equalizer_preset)
            .map(|(_, name, _)| (*name).to_string())
            .unwrap_or_else(|| "Flat".to_string())
    }

    pub fn set_equalizer_preset(&mut self, id: &str) {
        if let Some((_, _, gains)) = EQUALIZER_PRESETS.iter().find(|(pid, _, _)| *pid == id) {
            self.equalizer_gains = gains.to_vec();
            self.equalizer_preset = id.to_string();
            self.equalizer_enabled = true;
            self.plugins.equalizer = true;
        }
    }

    pub fn set_equalizer_gain(&mut self, band: usize, gain: f32) {
        if band < self.equalizer_gains.len() {
            self.equalizer_gains[band] = gain.clamp(-12.0, 12.0);
            self.equalizer_preset = "custom".to_string();
        }
    }
}

#[cfg(test)]
mod remote_config_tests {
    use super::AppSettings;

    #[test]
    fn legacy_saved_pc_pin_field_still_deserializes_and_is_ignored() {
        let value = serde_json::json!({
            "remotePcAddress": "192.168.18.47:47821",
            "remotePcToken": "729366",
            "titleBarMode": "custom"
        });
        let parsed: AppSettings = serde_json::from_value(value).expect("legacy settings parse");
        assert_eq!(parsed.remote_pc_address, "192.168.18.47:47821");
        assert_eq!(parsed.remote_pc_hostname, "");
        assert_eq!(parsed.title_bar_mode, "custom");
        // The legacy field is retained for compatibility but never used for auth.
        assert_eq!(parsed.remote_pc_token, "729366");
    }

    #[test]
    fn hostname_roundtrips_in_saved_pc_config() {
        let mut settings = AppSettings::default();
        settings.remote_pc_address = "192.168.18.47:47821".to_string();
        settings.remote_pc_hostname = "m1nem-artix".to_string();
        let value = serde_json::to_value(&settings).unwrap();
        let parsed: AppSettings = serde_json::from_value(value).unwrap();
        assert_eq!(parsed.remote_pc_hostname, "m1nem-artix");
        assert_eq!(parsed.remote_pc_address, "192.168.18.47:47821");
    }
}
