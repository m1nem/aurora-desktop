# AuroraMP Desktop v1.7.0

Native pure-Rust rewrite completed; the Tauri v2 / React / Vite stack and all legacy auth/login/2FA code have been removed.

## Highlights

- Rebuilt the desktop app as a single `iced` + `rodio`/`symphonia` Rust binary with Glass and Audio Terminal modes, embedded fonts/icons, and full-color cover art.
- Added synced lyrics with LRCLIB/Lyrics.ovh caching and pure-Rust romanization, Full Mode audio-reactive visualizer, YouTube Music search, yt-dlp/ffmpeg dependency installer, download queue, and toasts.
- Added right-click track context menus with automatic `Liked` playlist management, Up Next queue drawer, sleep timer, keyboard shortcuts overlay, drag-and-drop import, library sorting/liked filter, and playlist remote YouTube Music match-download.
- Removed all account/auth/2FA/email/keyring code and dependencies; local SQLite libraries from v1.6.0 remain readable without migration prompts.
- Performance overhaul: throttled/deduped MPRIS updates, lazy audio device enumeration, cached SVG handles, skipped hidden base-view rendering in Full Mode, smooth playback clock interpolation, and reduced idle tick rate.
- Quieted dependency logging (zbus/wgpu/iced/sqlx/cpal/etc.) while honoring `RUST_LOG`.
- Version bumped to v1.7.0; repository root is now the pure-Rust crate with updated `PKGBUILD`, `README.md`, and desktop integration.
