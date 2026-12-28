# AuroraMP Desktop v1.7.0

AuroraMP is a local-first desktop music player rewritten as a single native pure-Rust application using `iced` (wgpu / tiny-skia), `rodio` + `symphonia`, and SQLite (`sqlx`). There is no webview, Tauri runtime, Node.js, or online account system.

## Features

- **Glass & Audio Terminal modes** with six themes, custom player palette, embedded Liberation Sans + JetBrains Mono fonts, and full-color cover art in both modes.
- **Local library**: import MP3/folder, recover managed MP3s, drag-and-drop files or folders onto the window, SQLite persistence in `~/.local/share/aurora-desktop` (compatible with v1.6.0 settings/library data), full-color artwork, sorting (Recently Added / Title / Artist / Duration) and a **Liked** filter.
- **Right-click context menus** on Home, Library, Playlists, Search, and Queue: Like/Unlike (auto-maintains a `Liked` playlist with ordered `entryIds`), Play, Play Next, Add to Queue, Add to Playlist, Remove from Playlist, Track Details, Open File Location, and Copy Title – Artist.
- **Playback**: 10-band equalizer DSP, volume normalization, repeat/shuffle, Up Next queue drawer with reorder/remove/clear, sleep timer (15/30/45/60 min or end of track), and smooth interpolated progress.
- **Lyrics**: LRCLIB + Lyrics.ovh fetch/cache, synced LRC with click-to-seek, candidate picker, pure-Rust language detection and romanization (pinyin/kana/Cyrillic/Hangul), Lyrics drawer.
- **Full Mode**: clipped audio-reactive canvas visualizer with cover art, ambient glow, controls, and synced lyrics.
- **Search & downloads**: YouTube Music search, external yt-dlp mode, sequential download queue, managed/system/pip dependency installer with streaming logs, toasts.
- **Playlists**: Exportify UTF-8 CSV import with local matching plus YouTube Music remote matching/download queue with variant protection and live status; Export CSV.
- **Media integrations**: MPRIS2 media controls (sogou/souvlaki via zbus) with deduplicated updates, Discord Rich Presence IPC, in-process Jam session store, Linux desktop entry/default audio handler registration, and audio quality inspector.
- **Keyboard shortcuts**: Space, arrows, `M`, `S`, `R`, `L`, `F`, `Ctrl+F`, `?` / `Ctrl+/` help overlay, `Esc`.

## Build

Requirements: Rust 1.88+, system audio (ALSA/PipeWire), Vulkan or `ICED_BACKEND=tiny-skia`.

```bash
cargo check --all-targets
cargo test --lib
cargo build --release
./target/release/aurora-native
```

Optional external tools for `External · yt-dlp` search/download: `yt-dlp` and `ffmpeg` (installable from the in-app Dependencies modal).


## Bazzite / SteamOS / Fedora Atomic (Flatpak)

Download the single-file bundle or the auto-updating repository file from the GitHub Release:

```bash
# Direct single-file bundle (works offline, no repo setup needed)
flatpak install --user ./AuroraMP-1.7.0-x86_64.flatpak
flatpak run app.auroramp.desktop

# Auto-updating OSTree repository (.flatpakref)
flatpak install --user ./app.auroramp.desktop.flatpakref
```

The `.flatpakref` points to the GitHub Pages OSTree repository at `https://m1nem.github.io/aurora-desktop/flatpak`. Releases are GPG-signed when `FLATPAK_GPG_PRIVATE_KEY` and `FLATPAK_GPG_KEY_ID` repository secrets are configured; otherwise the workflow publishes an unsigned repository and warns in the run log. Inside the Flatpak sandbox the YouTube Downloader installer automatically uses the writable Managed app-local method instead of system package managers.

## Linux install

Use the included `PKGBUILD` (Arch Linux) or install manually:

```bash
sudo install -Dm755 target/release/aurora-native /usr/bin/auroramp
sudo install -Dm644 src/assets/icons/icon.png /usr/share/pixmaps/auroramp.png
```

AuroraMP can also write `~/.local/share/applications/auroramp.desktop` and register itself as the default audio player from Settings → Linux Desktop Integration.

## Data & compatibility

All user data lives under `~/.local/share/aurora-desktop` (`aurora.db`, `media/`, `plugins/`, `bin/`, `cover-cache/`). Settings and library are stored in the SQLite `meta` table using the v1.6.0 JSON envelopes; existing libraries/playlists remain readable and legacy WebKit localStorage / `native-local` rows are migrated once, read-only. No login, account, or 2FA rows are required or created.

## License

MIT — see `LICENSE`.
