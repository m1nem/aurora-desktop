use std::path::{Path, PathBuf};

use crate::error::{AppError, AppResult};

/// The local data directory is private to the user. Directories are `0700`.
fn restrict_permissions(path: &Path) -> AppResult<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let permissions = std::fs::Permissions::from_mode(0o700);
        std::fs::set_permissions(path, permissions)?;
    }
    Ok(())
}

/// Every writable location used by the desktop app. All directories live under
/// the XDG data dir (`~/.local/share/aurora-desktop` on Linux).
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub data_dir: PathBuf,
    pub db_file: PathBuf,
    pub media_dir: PathBuf,
    pub downloads_dir: PathBuf,
    pub uploads_dir: PathBuf,
    pub plugins_dir: PathBuf,
    pub bin_dir: PathBuf,
    pub backups_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub cover_cache_dir: PathBuf,
}

impl AppPaths {
    pub fn new() -> AppResult<Self> {
        let env_root = std::env::var_os("AURORA_APP_DATA_DIR").filter(|value| !value.is_empty());
        let root = match env_root {
            Some(value) => PathBuf::from(value),
            None => dirs::data_dir()
                .ok_or_else(|| AppError::internal("Could not determine the user data directory."))?
                .join("aurora-desktop"),
        };
        #[cfg(target_os = "android")]
        let cover_cache_dir = root
            .parent()
            .map(|files_dir| files_dir.join("cover_cache"))
            .unwrap_or_else(|| root.join("cover_cache"));
        #[cfg(not(target_os = "android"))]
        let cover_cache_dir = if std::env::var_os("AURORA_APP_DATA_DIR").is_some() {
            root.join("cover_cache")
        } else {
            dirs::cache_dir()
                .unwrap_or_else(|| root.clone())
                .join("auroramp")
                .join("covers")
        };
        Self::from_roots(root, cover_cache_dir)
    }

    pub fn from_root(root: PathBuf) -> AppResult<Self> {
        let cover_cache_dir = root.join("cover_cache");
        Self::from_roots(root, cover_cache_dir)
    }

    fn from_roots(root: PathBuf, cover_cache_dir: PathBuf) -> AppResult<Self> {
        let paths = Self {
            db_file: root.join("aurora.db"),
            media_dir: root.join("media"),
            downloads_dir: root.join("media").join("downloads"),
            uploads_dir: root.join("media").join("uploads"),
            plugins_dir: root.join("plugins"),
            bin_dir: root.join("bin"),
            backups_dir: root.join("backups"),
            logs_dir: root.join("logs"),
            cover_cache_dir,
            data_dir: root,
        };
        paths.ensure()?;
        Ok(paths)
    }

    pub fn ensure(&self) -> AppResult<()> {
        for dir in [
            &self.data_dir,
            &self.media_dir,
            &self.downloads_dir,
            &self.uploads_dir,
            &self.plugins_dir,
            &self.bin_dir,
            &self.backups_dir,
            &self.logs_dir,
            &self.cover_cache_dir,
        ] {
            std::fs::create_dir_all(dir)?;
            restrict_permissions(dir)?;
        }
        Ok(())
    }

    pub fn media_bucket(&self, bucket: &str) -> Option<&Path> {
        match bucket {
            "downloads" => Some(&self.downloads_dir),
            "uploads" => Some(&self.uploads_dir),
            _ => None,
        }
    }
}
