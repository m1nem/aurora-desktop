// Shared manifest schema for built-in and reviewed community plugins.
//
// This module is compiled both by `build.rs` (at build time) and by the
// application (for validation/tests), so dropping a reviewed plugin folder
// into `plugins/<id>/plugin.json` is enough to register it on desktop and
// Android after a rebuild.

use serde::{Deserialize, Serialize};

pub const PLUGIN_SCHEMA_VERSION: u32 = 1;

/// Built-in entries implemented by AuroraMP itself. Community plugins that
/// need native code must add an entry here during maintainer review; purely
/// declarative plugins do not need one.
pub const BUILTIN_ENTRIES: &[&str] = &[
    "builtin:yt-dlp",
    "builtin:discord",
    "builtin:lyrics-overlay",
    "builtin:equalizer",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginPlatform {
    Desktop,
    Android,
}

impl PluginPlatform {
    pub fn label(self) -> &'static str {
        match self {
            PluginPlatform::Desktop => "Desktop",
            PluginPlatform::Android => "Android",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginType {
    /// First-party/native module backed by AuroraMP code.
    Builtin,
    /// Portable manifest-only plugin: metadata, preferences and safe declared
    /// actions/settings that work on both desktop and Android.
    Declarative,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginSetting {
    pub key: String,
    pub label: String,
    #[serde(default)]
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginAction {
    pub id: String,
    pub label: String,
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginManifest {
    pub schema: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    #[serde(rename = "type")]
    pub plugin_type: PluginType,
    #[serde(default)]
    pub entry: String,
    pub platforms: Vec<PluginPlatform>,
    #[serde(default)]
    pub default_enabled: bool,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub settings: Vec<PluginSetting>,
    #[serde(default)]
    pub actions: Vec<PluginAction>,
    #[serde(default)]
    pub assets: Vec<String>,
}

fn is_safe_slug(value: &str, min: usize, max: usize) -> bool {
    let value = value.trim();
    if value.len() < min || value.len() > max {
        return false;
    }
    let mut chars = value.chars();
    match chars.next() {
        Some(first) if first.is_ascii_lowercase() || first.is_ascii_digit() => {}
        _ => return false,
    }
    value.chars().all(|ch| {
        ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-' || ch == '_'
    })
}

fn is_safe_relative_path(value: &str) -> bool {
    let value = value.trim();
    if value.is_empty() || value.len() > 160 || value.starts_with('/') {
        return false;
    }
    if value.contains('\\') || value.contains('\0') || value.contains(':') {
        return false;
    }
    let mut has_segment = false;
    for segment in value.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return false;
        }
        has_segment = true;
    }
    has_segment
}

impl PluginManifest {
    pub fn supports(&self, platform: PluginPlatform) -> bool {
        self.platforms.contains(&platform)
    }

    pub fn desktop_only(&self) -> bool {
        self.supports(PluginPlatform::Desktop) && !self.supports(PluginPlatform::Android)
    }

    pub fn validate(&self, folder: Option<&str>) -> Result<(), String> {
        if self.schema != PLUGIN_SCHEMA_VERSION {
            return Err(format!(
                "unsupported schema {} (expected {})",
                self.schema, PLUGIN_SCHEMA_VERSION
            ));
        }
        if !is_safe_slug(&self.id, 2, 64) {
            return Err(format!(
                "invalid plugin id '{}' (lowercase letters, digits, '-' or '_', 2..64 chars)",
                self.id
            ));
        }
        if let Some(folder) = folder {
            if !is_safe_slug(folder, 1, 64) || folder != self.id {
                return Err(format!(
                    "plugin folder '{}' must match manifest id '{}'",
                    folder, self.id
                ));
            }
        }
        if self.name.trim().is_empty() || self.name.len() > 120 {
            return Err("missing or oversized plugin name".to_string());
        }
        if self.author.trim().is_empty() || self.author.len() > 120 {
            return Err("missing or oversized plugin author".to_string());
        }
        if self.description.trim().is_empty() || self.description.len() > 800 {
            return Err("missing or oversized plugin description".to_string());
        }
        if self.version.trim().is_empty()
            || self.version.len() > 32
            || !self
                .version
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '+' | '_'))
        {
            return Err(format!("invalid plugin version '{}'", self.version));
        }
        if self.platforms.is_empty() {
            return Err("platforms must list at least one of desktop/android".to_string());
        }
        for (index, platform) in self.platforms.iter().enumerate() {
            if self.platforms[..index].contains(platform) {
                return Err("duplicate platform entry".to_string());
            }
        }
        match self.plugin_type {
            PluginType::Builtin => {
                if !BUILTIN_ENTRIES.contains(&self.entry.as_str()) {
                    return Err(format!(
                        "unknown built-in entry '{}' (expected one of {})",
                        self.entry,
                        BUILTIN_ENTRIES.join(", ")
                    ));
                }
                if !self.assets.is_empty() {
                    return Err("built-in plugins do not declare external assets".to_string());
                }
            }
            PluginType::Declarative => {
                if !self.entry.is_empty() {
                    if !is_safe_relative_path(&self.entry)
                        || !self.entry.starts_with("assets/")
                    {
                        return Err(format!(
                            "unsafe declarative entry '{}' (must be a relative path under assets/)",
                            self.entry
                        ));
                    }
                }
            }
        }
        for asset in &self.assets {
            if !is_safe_relative_path(asset) || !asset.starts_with("assets/") {
                return Err(format!(
                    "unsafe asset path '{}' (must be a relative path under assets/)",
                    asset
                ));
            }
        }
        let mut setting_keys = std::collections::HashSet::new();
        for setting in &self.settings {
            if !is_safe_slug(&setting.key, 1, 64) {
                return Err(format!("invalid setting key '{}'", setting.key));
            }
            if setting.label.trim().is_empty() || setting.label.len() > 120 {
                return Err(format!("invalid setting label for '{}'", setting.key));
            }
            if !setting.kind.is_empty() && !is_safe_slug(&setting.kind, 1, 32) {
                return Err(format!("invalid setting kind '{}'", setting.kind));
            }
            if !setting_keys.insert(setting.key.as_str()) {
                return Err(format!("duplicate setting key '{}'", setting.key));
            }
        }
        let mut action_ids = std::collections::HashSet::new();
        for action in &self.actions {
            if !is_safe_slug(&action.id, 1, 64) {
                return Err(format!("invalid action id '{}'", action.id));
            }
            if action.label.trim().is_empty() || action.label.len() > 120 {
                return Err(format!("invalid action label for '{}'", action.id));
            }
            if !is_safe_slug(&action.kind, 1, 48) {
                return Err(format!("invalid action kind '{}'", action.kind));
            }
            if !action_ids.insert(action.id.as_str()) {
                return Err(format!("duplicate action id '{}'", action.id));
            }
        }
        for capability in &self.capabilities {
            if !is_safe_slug(capability, 1, 64) {
                return Err(format!("invalid capability tag '{}'", capability));
            }
        }
        Ok(())
    }

    /// Resolves declared asset/entry paths inside the plugin directory,
    /// rejecting traversal or absolute paths before any filesystem access.
    pub fn resolve_plugin_path(
        plugin_dir: &std::path::Path,
        relative: &str,
    ) -> Result<std::path::PathBuf, String> {
        if !is_safe_relative_path(relative) {
            return Err(format!("unsafe plugin path '{}'", relative));
        }
        let joined = plugin_dir.join(relative);
        // Defense in depth: normalize and verify the parent stays inside the
        // plugin directory even if the manifest bypassed schema validation.
        let parent = joined.parent().unwrap_or(plugin_dir);
        if parent != plugin_dir && !parent.starts_with(plugin_dir) {
            return Err(format!("plugin path escapes plugin directory: '{}'", relative));
        }
        Ok(joined)
    }
}

pub fn parse_manifest(json: &str, folder: Option<&str>) -> Result<PluginManifest, String> {
    let manifest: PluginManifest =
        serde_json::from_str(json).map_err(|error| format!("invalid plugin.json: {error}"))?;
    manifest.validate(folder)?;
    Ok(manifest)
}
