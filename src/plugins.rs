//! Embedded plugin registry discovered at build time from `plugins/`.
//!
//! Approved community plugins are dropped into `plugins/<id>/plugin.json`
//! and picked up by `build.rs` on the next desktop and Android rebuild.

use std::path::Path;
use std::sync::OnceLock;

pub use crate::plugin_manifest::{
    BUILTIN_ENTRIES, PLUGIN_SCHEMA_VERSION, PluginAction, PluginManifest, PluginPlatform,
    PluginSetting, PluginType, parse_manifest,
};

mod registry {
    include!(concat!(env!("OUT_DIR"), "/plugin_registry.rs"));
}

fn parse_embedded() -> Vec<PluginManifest> {
    let mut manifests = Vec::new();
    for (folder, json) in registry::EMBEDDED_PLUGIN_JSON {
        match parse_manifest(json, Some(folder)) {
            Ok(manifest) => manifests.push(manifest),
            Err(error) => {
                log::error!("embedded plugin '{folder}' rejected: {error}");
            }
        }
    }
    manifests.sort_by(|a, b| a.id.cmp(&b.id));
    manifests
}

fn embedded_cache() -> &'static [PluginManifest] {
    static CACHE: OnceLock<Vec<PluginManifest>> = OnceLock::new();
    CACHE.get_or_init(parse_embedded).as_slice()
}

/// All validated plugins embedded into this build.
pub fn all() -> &'static [PluginManifest] {
    embedded_cache()
}

pub fn by_id(id: &str) -> Option<&'static PluginManifest> {
    all().iter().find(|plugin| plugin.id == id)
}

/// Plugins available for a platform. Desktop-only plugins are filtered out
/// gracefully on Android so they never expose broken controls.
pub fn for_platform(platform: PluginPlatform) -> Vec<&'static PluginManifest> {
    all()
        .iter()
        .filter(|plugin| plugin.supports(platform))
        .collect()
}

pub fn enabled_default(manifest: &PluginManifest) -> bool {
    manifest.default_enabled
}

/// Scans a `plugins/` directory (used by tests and for local tooling). The
/// build script performs the same validation against the repository folder.
pub fn discover_plugins_in(root: &Path) -> Result<Vec<PluginManifest>, String> {
    if !root.is_dir() {
        return Err(format!("plugins directory not found: {}", root.display()));
    }
    let mut folders: Vec<_> = std::fs::read_dir(root)
        .map_err(|error| format!("could not read {}: {error}", root.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .filter(|path| {
            path.file_name()
                .map(|name| {
                    let name = name.to_string_lossy();
                    !name.starts_with('_') && !name.starts_with('.')
                })
                .unwrap_or(false)
        })
        .collect();
    folders.sort();
    let mut manifests = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for folder in folders {
        let folder_name = folder
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        let manifest_path = folder.join("plugin.json");
        if !manifest_path.is_file() {
            return Err(format!(
                "plugin folder '{folder_name}' is missing plugin.json"
            ));
        }
        let json = std::fs::read_to_string(&manifest_path)
            .map_err(|error| format!("could not read {}: {error}", manifest_path.display()))?;
        let manifest = parse_manifest(&json, Some(&folder_name))?;
        if !seen.insert(manifest.id.clone()) {
            return Err(format!("duplicate plugin id '{}'", manifest.id));
        }
        manifests.push(manifest);
    }
    manifests.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(manifests)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const VALID: &str = r#"{
        "schema": 1,
        "id": "sample-plugin",
        "name": "Sample Plugin",
        "version": "1.0.0",
        "author": "Tester",
        "description": "A safe declarative sample.",
        "type": "declarative",
        "entry": "",
        "platforms": ["desktop", "android"],
        "defaultEnabled": false,
        "capabilities": ["community"],
        "settings": [{"key": "feature", "label": "Enable feature", "kind": "toggle"}],
        "actions": [],
        "assets": ["assets/preview.svg"]
    }"#;

    fn temp_plugins_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "aurora-plugins-test-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn parses_and_validates_manifest_fields() {
        let manifest = parse_manifest(VALID, Some("sample-plugin")).expect("valid manifest");
        assert_eq!(manifest.id, "sample-plugin");
        assert_eq!(manifest.plugin_type, PluginType::Declarative);
        assert!(manifest.supports(PluginPlatform::Desktop));
        assert!(manifest.supports(PluginPlatform::Android));
        assert_eq!(manifest.settings.len(), 1);
        assert!(parse_manifest(VALID, Some("wrong-folder")).is_err());
        assert!(parse_manifest(r#"{"schema":1,"id":"x"}"#, None).is_err());
        assert!(parse_manifest(&VALID.replace("sample-plugin", "Bad/ID"), None).is_err());
        assert!(parse_manifest(&VALID.replace("sample-plugin", "../escape"), None).is_err());
        assert!(parse_manifest(&VALID.replace("\"Sample Plugin\"", "\"\""), None).is_err());
    }

    #[test]
    fn rejects_unsafe_paths_and_unknown_builtin_entries() {
        let unsafe_assets = [
            "../escape.svg",
            "/etc/passwd",
            "assets/../../secret",
            "assets\\preview.svg",
            "C:/Windows/system32",
            "other/preview.svg",
        ];
        for asset in unsafe_assets {
            let json = VALID.replace("assets/preview.svg", asset);
            assert!(
                parse_manifest(&json, Some("sample-plugin")).is_err(),
                "asset should be rejected: {asset}"
            );
        }
        let unsafe_entry = VALID.replace("\"entry\": \"\"", "\"entry\": \"../run.sh\"");
        assert!(parse_manifest(&unsafe_entry, Some("sample-plugin")).is_err());
        let unknown_builtin = VALID
            .replace("\"type\": \"declarative\"", "\"type\": \"builtin\"")
            .replace("\"entry\": \"\"", "\"entry\": \"builtin:unknown\"");
        assert!(parse_manifest(&unknown_builtin, Some("sample-plugin")).is_err());
        let builtin_with_assets = VALID
            .replace("\"type\": \"declarative\"", "\"type\": \"builtin\"")
            .replace("\"entry\": \"\"", "\"entry\": \"builtin:yt-dlp\"");
        assert!(parse_manifest(&builtin_with_assets, Some("sample-plugin")).is_err());
    }

    #[test]
    fn filters_desktop_only_plugins_on_android() {
        let desktop = for_platform(PluginPlatform::Desktop);
        let android = for_platform(PluginPlatform::Android);
        let desktop_ids: Vec<&str> = desktop.iter().map(|p| p.id.as_str()).collect();
        let android_ids: Vec<&str> = android.iter().map(|p| p.id.as_str()).collect();
        assert!(desktop_ids.contains(&"discord-rich-presence"));
        assert!(!android_ids.contains(&"discord-rich-presence"));
        assert!(android_ids.contains(&"yt-dlp"));
        assert!(desktop_ids.contains(&"yt-dlp"));
        assert!(android.iter().all(|p| p.supports(PluginPlatform::Android)));
    }

    #[test]
    fn embedded_registry_discovers_repository_plugins() {
        let manifests = discover_plugins_in(Path::new(env!("CARGO_MANIFEST_DIR")).join("plugins").as_path())
            .expect("discover repo plugins");
        let ids: Vec<&str> = manifests.iter().map(|p| p.id.as_str()).collect();
        for expected in ["equalizer", "lyrics-overlay", "yt-dlp", "discord-rich-presence"] {
            assert!(ids.contains(&expected), "missing embedded plugin {expected}");
            assert!(by_id(expected).is_some(), "missing embedded registry {expected}");
        }
        assert!(!ids.iter().any(|id| id.starts_with('_')));
    }

    #[test]
    fn discovers_new_plugin_directory_without_code_edits() {
        let root = temp_plugins_dir("discover");
        let plugin_dir = root.join("sample-plugin");
        std::fs::create_dir_all(&plugin_dir).unwrap();
        std::fs::write(plugin_dir.join("plugin.json"), VALID).unwrap();
        let found = discover_plugins_in(&root).expect("discover temp plugin");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "sample-plugin");
        // A folder with an invalid manifest fails validation instead of silently disappearing.
        std::fs::write(
            plugin_dir.join("plugin.json"),
            VALID.replace("sample-plugin", "Bad ID"),
        )
        .unwrap();
        assert!(discover_plugins_in(&root).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}
