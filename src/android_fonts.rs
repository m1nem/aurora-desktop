//! Runtime registration of Android system fallback fonts.
//!
//! `fontdb::Database::load_system_fonts()` relies on fontconfig on Unix, which
//! does not exist on Android. Iced's cosmic-text font system therefore only has
//! the bundled Latin/monospace faces on Android, causing CJK and Cyrillic text
//! to render as tofu boxes. We probe the verified Android system font paths and
//! references from `/system/etc/fonts.xml`, then register them into cosmic-text
//! before the first frame is shaped.

use std::path::{Path, PathBuf};

/// Preferred font files in priority order. These cover:
/// - Roboto: Latin Extended (Polish ą ć ę ł ń ó ś ź ż), Cyrillic, Greek, symbols
/// - NotoSansCJK: Han/Kanji, Hiragana, Katakana, Hangul, CJK symbols
/// - DroidSansMono: monospace fallback for Audio Terminal
/// - NotoColorEmoji: common emoji/symbol fallback (optional)
const PREFERRED_FONTS: &[&str] = &[
    "Roboto-Regular.ttf",
    "RobotoStatic-Regular.ttf",
    "NotoSansCJK-Regular.ttc",
    "DroidSansMono.ttf",
    "NotoColorEmoji.ttf",
];

const FALLBACK_PATTERNS: &[&str] = &[
    "NotoSansCJK",
    "Roboto-Regular",
    "RobotoStatic",
    "DroidSansMono",
    "NotoSansSymbols",
    "NotoSansMath",
    "NotoColorEmoji",
];

/// Extracts font file references from Android's fonts.xml without trusting any
/// path separators (only plain file names are returned).
pub fn parse_font_xml_references(xml: &str) -> Vec<String> {
    let mut refs = Vec::new();
    let bytes = xml.as_bytes();
    let mut start = 0usize;
    while start < bytes.len() {
        let Some(rel_dot) = xml[start..].find('.') else {
            break;
        };
        let dot = start + rel_dot;
        let ext_end = xml[dot + 1..]
            .find(|c: char| !c.is_ascii_alphanumeric())
            .map(|offset| dot + 1 + offset)
            .unwrap_or(xml.len());
        let ext = &xml[dot + 1..ext_end].to_ascii_lowercase();
        if matches!(ext.as_str(), "ttf" | "ttc" | "otf" | "otc") {
            // Walk back over the allowed file-name characters.
            let mut name_start = dot;
            while name_start > 0 {
                let ch = bytes[name_start - 1] as char;
                if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.') {
                    name_start -= 1;
                } else {
                    break;
                }
            }
            let name = &xml[name_start..ext_end];
            if !name.is_empty()
                && !name.contains('/')
                && !name.contains('\\')
                && !name.contains("..")
                && !refs.iter().any(|existing| existing == name)
            {
                refs.push(name.to_string());
            }
            start = ext_end.max(dot + 1);
        } else {
            start = dot + 1;
        }
    }
    refs
}

/// Returns existing, deduplicated system font paths for Android fallback.
pub fn select_android_fallback_fonts(fonts_dir: &Path, xml: &str) -> Vec<PathBuf> {
    let mut names: Vec<String> = Vec::new();
    let mut push_unique = |name: &str| {
        if !names.iter().any(|existing| existing == name) {
            names.push(name.to_string());
        }
    };
    let xml_refs = parse_font_xml_references(xml);
    for preferred in PREFERRED_FONTS {
        if fonts_dir.join(preferred).is_file() || xml_refs.iter().any(|r| r == preferred) {
            push_unique(preferred);
        }
    }
    for reference in &xml_refs {
        if FALLBACK_PATTERNS
            .iter()
            .any(|pattern| reference.starts_with(pattern))
        {
            push_unique(reference);
        }
    }
    names
        .into_iter()
        .filter_map(|name| {
            if name.contains('/') || name.contains('\\') || name.contains("..") {
                return None;
            }
            let path = fonts_dir.join(&name);
            path.is_file().then_some(path)
        })
        .take(12)
        .collect()
}

#[cfg(target_os = "android")]
pub fn install_system_fallbacks() {
    let fonts_dir = Path::new("/system/fonts");
    let mut xml = String::new();
    for path in ["/system/etc/fonts.xml", "/system/etc/fonts_additional.xml"] {
        if let Ok(contents) = std::fs::read_to_string(path) {
            xml.push_str(&contents);
            xml.push('\n');
        }
    }
    let paths = select_android_fallback_fonts(fonts_dir, &xml);
    if paths.is_empty() {
        log::warn!("Android font fallback: no system fonts found under /system/fonts");
        return;
    }
    let Ok(mut guard) = iced::advanced::graphics::text::font_system().write() else {
        log::warn!("Android font fallback: font system lock poisoned");
        return;
    };
    let db = guard.raw().db_mut();
    for path in paths {
        match db.load_font_file(&path) {
            Ok(()) => log::info!("Android font fallback loaded {}", path.display()),
            Err(error) => log::warn!("Android font fallback failed for {}: {error}", path.display()),
        }
    }
}

#[cfg(test)]
mod android_font_tests {
    use super::*;

    #[test]
    fn xml_parser_extracts_only_safe_font_names_and_dedupes() {
        let xml = r#"
            <family name="sans-serif"><font>Roboto-Regular.ttf</font></family>
            <family><font>/system/fonts/NotoSansCJK-Regular.ttc</font></family>
            <family><font>../evil.ttf</font></family>
            <family><font>Roboto-Regular.ttf</font></family>
            <family><font>DroidSansMono.ttf</font></family>
        "#;
        let refs = parse_font_xml_references(xml);
        assert!(refs.contains(&"Roboto-Regular.ttf".to_string()));
        assert!(refs.contains(&"NotoSansCJK-Regular.ttc".to_string()));
        assert!(refs.contains(&"DroidSansMono.ttf".to_string()));
        assert_eq!(refs.iter().filter(|r| *r == "Roboto-Regular.ttf").count(), 1);
        assert!(refs.iter().all(|r| !r.contains('/') && !r.contains("..")));
    }

    #[test]
    fn selection_uses_verified_paths_and_gracefully_skips_missing() {
        let dir = std::env::temp_dir().join(format!("aurora-fonts-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Roboto-Regular.ttf"), b"font").unwrap();
        std::fs::write(dir.join("NotoSansCJK-Regular.ttc"), b"font").unwrap();
        let xml = "<family><font>Roboto-Regular.ttf</font></family>";
        let selected = select_android_fallback_fonts(&dir, xml);
        assert_eq!(selected.len(), 2);
        assert!(selected.iter().any(|p| p.ends_with("Roboto-Regular.ttf")));
        assert!(selected.iter().any(|p| p.ends_with("NotoSansCJK-Regular.ttc")));
        assert!(selected.iter().all(|p| p.parent() == Some(dir.as_path())));
        let bad = select_android_fallback_fonts(Path::new("/nonexistent-font-dir"), xml);
        assert!(bad.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
