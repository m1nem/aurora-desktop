# AuroraMP v1.7.0 Native Parity Audit

Branch: `rewrite/native-rust`. Root is now the pure-Rust `iced` application; the previous Tauri v2 / React / Vite stack and all account/auth/2FA code were removed after migration.

## Routes (8 total)

| Route | Status | Notes |
| --- | --- | --- |
| Home | exact (native) | Glass/Terminal hero, waveform, bento cards, recent tracks, right-click menus, full-color covers |
| Search | exact (native) | YouTube Music + External yt-dlp modes, search, download queue, context menus |
| Library | exact (native) | Import/Recover, drag-and-drop, sorting (Recently Added/Title/Artist/Duration), Liked filter, context menus |
| Playlists | exact (native) | Create/rename/delete/reorder/export, Exportify CSV import with local match + remote YouTube Music match-download queue and variant protection |
| Marketplace | exact (native scope) | Plugins/Themes tabs, built-in module toggles, dependency installer, theme cards, Jam WIP panel, honest legacy iframe plugin boundary |
| Developers | exact (native scope) | Token/class tables, manifest schema, host API docs, honest no-WebKit plugin migration notice |
| Settings | exact (native) | All modes/themes/audio/EQ/lyrics/titlebar/Discord/yt-dlp/desktop integration/storage; Glass Effects hidden in Terminal |
| Track Details | exact (native) | Metadata, share link, audio quality inspector with managed-media path validation |

## Shell, Modals & Overlays

| Component | Status |
| --- | --- |
| Titlebar / Sidebar / Dock / Changelog / What's New | exact |
| Full Mode visualizer + Lyrics drawer (synced LRC, pure-Rust romanization) | exact |
| Equalizer, Onboarding 7-step, Import prompt, Dependency Installer, Download Queue, Toasts | exact |
| Context menus (Like/Liked auto-playlist, Play, Play Next, Add to Queue, Add to Playlist, Remove from Playlist, Track Details, Open Location, Copy) | exact |
| Up Next queue drawer (reorder/remove/clear + sleep timer) + Shortcuts overlay | exact |
| Playlist picker modal + Jam panel | exact |
| Drag-and-drop import | exact (drops import files/folders; appends to active playlist when Playlists route is open) |

## Backend Modules (all in `src/backend/`)

- Ported: audio engine/dsp/analysis/normalization, SQLite database (meta/local library/plugins, no account tables required), models, storage paths (no secrets/keyring), media metadata/mime/storage/download/ytdlp/installer, networking (YouTube Music, yt-dlp fallback, LRCLIB/Lyrics.ovh, romanization), services, error, media_controls (MPRIS2 with deduplicated updates), Discord IPC, Jam store, desktop integration (`xdg-mime` + `.desktop` + icon).
- Removed: all account/login/2FA/TOTP/scrypt/email/keyring modules and dependencies; existing SQLite libraries remain readable via `meta` keys and legacy `libraries` table.
- Optimizations: filtered dependency logging, lazy audio device enumeration, deduplicated D-Bus media updates, cached SVG handles, skipped hidden base rendering in Full Mode, interpolated playback clock, reduced idle tick rate, async SQLite/HTTP/yt-dlp/cover work.
- Remaining known limitation: legacy HTML/JS `<iframe>` community plugins are not executed in native mode; built-in modules run natively and legacy files are documented rather than exposed as fake toggles.
