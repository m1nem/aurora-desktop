//! Persistent, compact album-cover disk cache shared by desktop and Android.
//!
//! Files are encoded thumbnails (JPEG/PNG/WebP) stored under an app-specific
//! directory with a deterministic SHA-256 filename key. Writes are atomic
//! (temp file + rename) and controlled by the `save_album_cover_cache` setting.

use std::io::Cursor;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use iced::widget::image::Handle as ImageHandle;

pub const COVER_CACHE_DISK_MAX_DIM: u32 = 512;
pub const COVER_CACHE_MEMORY_MAX_DIM: u32 = 256;
const COVER_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp"];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CoverCacheStats {
    pub files: usize,
    pub bytes: u64,
}

pub fn format_cover_cache_stats(stats: CoverCacheStats) -> String {
    let size = if stats.bytes >= 1024 * 1024 {
        format!("{:.1} MB", stats.bytes as f64 / (1024.0 * 1024.0))
    } else if stats.bytes >= 1024 {
        format!("{:.1} KB", stats.bytes as f64 / 1024.0)
    } else {
        format!("{} B", stats.bytes)
    };
    format!("{size} · {} covers", stats.files)
}

/// Deterministic filename key for a track id / YouTube id / file hash / URL hash.
pub fn cover_cache_key(identifier: &str) -> String {
    let normalized = identifier.trim();
    let mut hasher = Sha256::new();
    hasher.update(b"aurora-cover-v1\0");
    hasher.update(if normalized.is_empty() { b"unknown".as_slice() } else { normalized.as_bytes() });
    let digest = hasher.finalize();
    hex::encode(&digest[..16])
}

pub fn cover_cache_path(dir: &Path, identifier: &str) -> Option<PathBuf> {
    let key = cover_cache_key(identifier);
    for ext in COVER_EXTENSIONS {
        let candidate = dir.join(format!("{key}.{ext}"));
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn load_cover_bytes(dir: &Path, identifier: &str) -> Option<Vec<u8>> {
    let path = cover_cache_path(dir, identifier)?;
    std::fs::read(path).ok()
}

pub fn load_cover_handle(dir: &Path, identifier: &str, max_dim: u32) -> Option<ImageHandle> {
    let bytes = load_cover_bytes(dir, identifier)?;
    let image = image::load_from_memory(&bytes).ok()?;
    let thumb = image.thumbnail(max_dim, max_dim).to_rgba8();
    let (width, height) = thumb.dimensions();
    Some(ImageHandle::from_rgba(width, height, thumb.into_raw()))
}

pub fn encode_cover_jpeg(raw: &[u8], max_dim: u32) -> Option<Vec<u8>> {
    let image = image::load_from_memory(raw).ok()?;
    let rgb = image.thumbnail(max_dim, max_dim).to_rgb8();
    let mut out = Cursor::new(Vec::new());
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 82);
    encoder.encode_image(&rgb).ok()?;
    Some(out.into_inner())
}

pub fn encode_rgba_handle_jpeg(handle: &ImageHandle, max_dim: u32) -> Option<Vec<u8>> {
    let ImageHandle::Rgba { width, height, pixels, .. } = handle else {
        return None;
    };
    let image = image::RgbaImage::from_raw(*width, *height, pixels.to_vec())?;
    let rgb = image::DynamicImage::ImageRgba8(image).thumbnail(max_dim, max_dim).to_rgb8();
    let mut out = Cursor::new(Vec::new());
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 82);
    encoder.encode_image(&rgb).ok()?;
    Some(out.into_inner())
}

fn write_encoded_atomic(dir: &Path, identifier: &str, encoded: &[u8]) -> Option<PathBuf> {
    std::fs::create_dir_all(dir).ok()?;
    let key = cover_cache_key(identifier);
    let target = dir.join(format!("{key}.jpg"));
    let temp = dir.join(format!(".{key}.{}.tmp", uuid::Uuid::new_v4().simple()));
    if crate::backend::storage::write_private(&temp, encoded).is_err() {
        let _ = std::fs::remove_file(&temp);
        return None;
    }
    if std::fs::rename(&temp, &target).is_err() {
        let _ = std::fs::remove_file(&temp);
        return None;
    }
    // Remove stale alternative-extension copies for the same key.
    for ext in COVER_EXTENSIONS {
        if *ext == "jpg" {
            continue;
        }
        let stale = dir.join(format!("{key}.{ext}"));
        if stale.is_file() {
            let _ = std::fs::remove_file(stale);
        }
    }
    Some(target)
}

/// Persists raw encoded cover bytes as a compact JPEG thumbnail.
/// Returns `None` without touching disk when caching is disabled.
pub fn store_cover_bytes(
    dir: &Path,
    identifier: &str,
    raw: &[u8],
    enabled: bool,
    max_dim: u32,
) -> Option<PathBuf> {
    if !enabled {
        return None;
    }
    let encoded = encode_cover_jpeg(raw, max_dim)?;
    write_encoded_atomic(dir, identifier, &encoded)
}

/// Persists an in-memory RGBA handle as a compact JPEG thumbnail.
pub fn store_cover_handle(
    dir: &Path,
    identifier: &str,
    handle: &ImageHandle,
    enabled: bool,
    max_dim: u32,
) -> Option<PathBuf> {
    if !enabled {
        return None;
    }
    let encoded = encode_rgba_handle_jpeg(handle, max_dim)?;
    write_encoded_atomic(dir, identifier, &encoded)
}

pub fn cover_cache_stats(dir: &Path) -> CoverCacheStats {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return CoverCacheStats::default();
    };
    let mut stats = CoverCacheStats::default();
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        let path = entry.path();
        let ext = path
            .extension()
            .and_then(|value| value.to_str())
            .map(|value| value.to_ascii_lowercase())
            .unwrap_or_default();
        if COVER_EXTENSIONS.iter().any(|allowed| *allowed == ext) {
            stats.files += 1;
            stats.bytes = stats.bytes.saturating_add(meta.len());
        }
    }
    stats
}

pub fn clear_cover_cache(dir: &Path) -> Result<CoverCacheStats, String> {
    if dir.exists() {
        let entries = std::fs::read_dir(dir).map_err(|error| error.to_string())?;
        for entry in entries.flatten() {
            let path = entry.path();
            let result = if path.is_dir() {
                std::fs::remove_dir_all(&path)
            } else {
                std::fs::remove_file(&path)
            };
            result.map_err(|error| format!("Could not remove {}: {error}", path.display()))?;
        }
    } else {
        std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    }
    Ok(cover_cache_stats(dir))
}

#[cfg(test)]
mod cover_cache_tests {
    use super::*;

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("aurora-covers-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample_png(color: [u8; 4]) -> Vec<u8> {
        let image = image::RgbaImage::from_pixel(64, 64, image::Rgba(color));
        let mut cursor = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image)
            .write_to(&mut cursor, image::ImageFormat::Png)
            .unwrap();
        cursor.into_inner()
    }

    #[test]
    fn keys_are_deterministic_and_distinct() {
        assert_eq!(cover_cache_key("abc123"), cover_cache_key("  abc123  "));
        assert_ne!(cover_cache_key("abc123"), cover_cache_key("def456"));
        assert_eq!(cover_cache_key("abc123").len(), 32);
        assert!(cover_cache_key("../../etc/passwd")
            .chars()
            .all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn default_setting_is_enabled() {
        assert!(crate::settings::AppSettings::default().save_album_cover_cache);
    }

    #[test]
    fn save_load_roundtrip_and_clear_resets_stats() {
        let dir = temp_dir();
        let id = "video-id-1";
        let png = sample_png([220, 40, 80, 255]);
        let path = store_cover_bytes(&dir, id, &png, true, 64).expect("stored");
        assert!(path.is_file());
        let loaded = load_cover_bytes(&dir, id).expect("load");
        assert!(loaded.starts_with(&[0xFF, 0xD8]), "stored as compact JPEG");
        assert!(load_cover_handle(&dir, id, 64).is_some());
        let stats = cover_cache_stats(&dir);
        assert_eq!(stats.files, 1);
        assert!(stats.bytes > 0);
        assert!(format_cover_cache_stats(stats).contains("1 covers"));
        let cleared = clear_cover_cache(&dir).expect("clear");
        assert_eq!(cleared, CoverCacheStats::default());
        assert_eq!(cover_cache_stats(&dir), CoverCacheStats::default());
        assert!(load_cover_bytes(&dir, id).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn toggle_off_skips_all_disk_writes() {
        let dir = temp_dir();
        let png = sample_png([10, 120, 220, 255]);
        assert!(store_cover_bytes(&dir, "off-track", &png, false, 64).is_none());
        assert_eq!(cover_cache_stats(&dir), CoverCacheStats::default());
        assert!(!dir.join("off-track.jpg").exists());
        assert!(load_cover_bytes(&dir, "off-track").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
