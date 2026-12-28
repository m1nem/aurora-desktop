# AuroraMP v1.6.0 Native Parity Audit

Branch: `rewrite/native-rust`. Reference: `src/` + `src-tauri/` at `9d07eae` (v1.6.0).
All work is in `aurora-native/`; the Tauri app remains intact.

## Routes (v1.6.0 `src/App.tsx`)

| Route | Sidebar entry / label | Status | Notes |
| --- | --- | --- | --- |
| `/` Home | `01 HOME` House | exact (Glass + Terminal layout) | Exact hero, waveform, 4 bento cards, Recent 8 rows; Terminal exact banner/cards/recent TrackList header+filter; terminal recent row click uses Play button |
| `/library` Library | `03 LIBRARY` Library | exact | Exact header copy, Recover MP3s / Import MP3 / Import Folder, TrackList header/count/filter, rows, pagination, remove; native path prompt replaces HTML file picker |
| `/playlists` Playlists | `04 PLAYLISTS` ListMusic | partial | Exact header, import CSV, create/export row, 3-col card grid, active playlist header/rename/Play All, duplicate-safe `entryIds`, reorder/remove, Exportify CSV local matching; YT Music match/download pending so unmatched CSV rows are reported, not downloaded |
| `/settings` Settings | `06 SETTINGS` Settings | partial | Exact Appearance & Plugins, Lyrics Display, Full Mode Visualization, Window Title Bar, Audio Output, Volume Normalization, Discord RPC, YouTube Downloader, Setup, Storage sections; real Audio Output, 10-band DSP EQ, normalization, visualization, titlebar mode wired; theme gallery + inline EQ added per turn request; Discord/yt-dlp transport pending |
| `/search` Search | `02 SEARCH` Search | exact | Music Search (YouTube Music) + External yt-dlp modes, plugin-off panel, search bar, full-color result rows, download actions, notices, installer steering |
| `/marketplace` Marketplace | `05 MARKETPLACE` Store | exact (native scope) | Plugins/Themes tabs, real built-in plugin toggles + yt-dlp status/installer/Equalizer links, Jam WIP session create/join/leave panel, theme gallery wired to native themes, honest Custom CSS + legacy iframe plugin boundary notice |
| `/developers` Developers | footer `Dev Docs` / `[ DEV DOCS ]` | exact (native scope) | CSS token/class tables, built-in manifest schema, host API docs, local preference schema, honest native no-WebKit iframe plugin boundary and Discord submission link |
| `/track/:id` Track details | Discord RPC deep link | exact | Track metadata card, Play Track, Copy Share Link, Audio Quality Inspector (codec/container/bitrate/sample rate/bit depth/channels/duration/size/class/notes) via managed media path |

## Shell, Modals & Overlays

| Component | v1.6.0 behavior | Status |
| --- | --- | --- |
| TitleBar | 36px-class custom bar, logo + `aurora / route`, Ko-fi pill, 24px min/max/close circles | exact (Glass + Terminal; drag, double-click maximize/restore, min/max/close wired) |
| Sidebar | Order Home/Search/Library/Playlists/Marketplace/Settings; Glass brand/pill, floating 24px card, What's New + v1.6.0 + unread, active theme/customize/dev docs card; Terminal AURORA_MP/LOCAL, numbered `>` rows, wrapped footer links | exact (both modes; no unread counter because changelog auto-open marks seen) |
| Player dock | Glass floating 28px 3-column dock with cover/title/artist, circular transport, seek timestamps, Lyrics/Full pills, volume pill; Terminal fixed bracket controls + `[ SHUF ]`, `[ PLAY ]`, repeat modes, progress, `[ FULL ]`, `[ LYRICS ]`, VOL box | exact layout & real playback; Lyrics and Full Mode open the ported views |
| Onboarding | 7 steps: Welcome, Audio output, Equalizer, Appearance, Lyrics display, Music library, Ready; Glass stepper 1/7, Terminal step grid, Back/Skip/Continue/Finish | partial (full 7-step flow, settings wiring, audio/EQ/theme/titlebar/lyrics/library steps; native path prompt for import) |
| What's New / Changelog | Real GitHub release/compare/tag fetch, cache TTL, rendered bullets, GitHub + Got it, auto-open on version upgrade | exact (native `reqwest` + meta cache key `aurora-changelog-cache-v1`) |
| EqualizerSettingsModal | Glass/Terminal modal with enable switch, preset select, reset flat, 10 band sliders | partial (all controls usable inline in Settings; modal shell not used) |
| Import / Add-to-Playlist | Native file picker, anchored playlist popover | adapted (path prompt modal / inline popover with same fields and actions) |
| Dependency Installer | yt-dlp/ffmpeg installer with pkexec on Linux | exact | Managed/system/pip methods, plan/status pills, command preview, streaming progress log, copy manual commands, re-check, toasts |
| Now Playing / Lyrics Panel | Fullscreen visualizer and lyrics drawer | exact | LRCLIB/Lyrics.ovh fetch + SQLite cache, synced LRC with click-to-seek, candidate picker, pure-Rust romanization toggle, warnings; Full Mode canvas visualizer + controls + lyrics |
| Toast / Download Queue / Plugin Runtime / Startup Files | Host toasts, queue bar, sandbox, OS open-with | toasts exact (stacked host, 4.5s auto-dismiss); download queue exact (selection, sequential queue, cancel, retry failed, clear); plugin runtime/startup files pending |

## Design Tokens

Ported from `src/styles/globals.css` + `ThemeInjector.tsx` + `themes.ts` into `theme.rs`:
- Exact runtime `mixHex` token generation for all 6 presets (`Green Phosphor`, `Cool Monospace`, `Amber CRT`, `Crimson Night`, `Ultraviolet`, `Paper Mono`) and both modes.
- `--term-*`, `--glass-*`, rgba surface/row/hover/input/border/highlight/shadow/accent/aurora/scrim/modal values; readable accent contrast; root `fontSize` drives Tailwind rem scaling (`t.s()`).
- Glass aurora radial-gradient backdrop baked once per token change; pre-blurred embedded cover backdrop computed once per track change; square outer frame (`radius 0`), rounded inner Glass panels (24/18/16/12px, pills 999px), crisp 1px Terminal borders.
- Typography: embedded JetBrains Mono regular/medium/semibold/bold (Terminal + mono data UI) and Liberation Sans Regular/Bold (Glass UI sans); exact Lucide icon paths extracted from `lucide-react` and embedded via SVG handles; canonical AuroraMP monochrome mark + green phosphor tile.

## Backend Modules (`src-tauri/src`)

| Module | Status | Notes |
| --- | --- | --- |
| `audio_engine.rs` | adapted | `tauri::State` command wrappers stripped; reused rodio/symphonia engine + device/seek/EQ/normalization paths |
| `audio_dsp.rs` | ported | verbatim incl tests |
| `audio_analysis.rs` | ported | verbatim incl tests |
| `audio_normalization.rs` | ported | verbatim incl tests |
| `database/*` (mod/library/meta/users/sessions/challenges/plugins) | ported | SQLite WAL schema untouched; `meta` now stores exact v1.6.0 guest keys |
| `models/*` | ported | verbatim |
| `storage/*` (paths/secrets/mod) | ported | same `~/.local/share/aurora-desktop` paths, private perms, keyring |
| `media/{metadata,mime,storage}.rs` | ported | verbatim incl tests |
| `services/{library,preferences}.rs` | ported | verbatim incl tests |
| `error.rs` | ported | verbatim |
| `services/csv_import.rs` | adapted | Exportify header/duration/matching logic reimplemented locally in `state.rs`; remote YT Music/download half pending |
| `commands/*` | adapted | Auth/library/media/plugins/misc commands replaced by native `Message` handlers; auth/plugins handlers still pending |
| `media_controls.rs` | adapted | `souvlaki` MPRIS2 worker kept alive for full lifetime with event queue; Tauri emit/get_webview_window replaced by iced tasks |
| `state.rs` | adapted | App state replaces Tauri managed state; `AppState` DB/session settings loading via meta |
| `networking/*` (youtube/ytmusic/lyrics) | ported | LRCLIB + Lyrics.ovh fetch/cache/parse, YouTube Music search, yt-dlp fallback search, pure-Rust detection/romanization (pinyin + kana/Cyrillic/Hangul) |
| `media/metadata.rs` quality inspector | wired | `inspect_audio_file` exposed through native Track route with managed-media path validation |
| `media/{ytdlp,installer,download}.rs` | ported | yt-dlp/ffmpeg status + managed/pip/system installer with streaming progress, yt-dlp download into library |
| `auth/*` + `commands/auth.rs` | pending | scrypt/TOTP/2FA/keyring not yet wired to UI |
| `discord/mod.rs` | ported | Unix socket / Windows named-pipe Rich Presence worker, activity payload, probe/clear/status + settings wiring |
| `jam/mod.rs` | ported | in-memory session store (publish/join/poll/leave/TTL) wired to Marketplace Jam panel + Discord session ID |
| `marketplace/mod.rs` | pending | |
| `plugins/mod.rs` | pending | |
| `migrations/legacy.rs` | pending | Native migration imports WebKit localStorage directly instead |
| `desktop.rs` | pending | xdg-mime integration pending |

## Invented Deviations Removed / Aligned

- Removed invented `native-local` user row writes and `native-preferences.json` sidecar writes from normal operation. Exact `aurora-settings` / `aurora-library-v1` zustand JSON envelopes are stored in existing SQLite `meta` table. One-time migration reads (read-only) the v1.6.0 WebKit localStorage SQLite files and maps legacy `native-local` DB row / old sidecar only if present; nothing is deleted.
- Removed invented Library scan-folder input and Scan button; replaced with exact Recover MP3s / Import MP3 / Import Folder header. Native path prompt is a documented adaptation of the HTML file picker.
- Removed invented topbar Glass/Terminal and theme-cycle buttons; titlebar now exact `aurora / route`, Ko-fi, min/max/close.
- Incremented old invented 5-route sidebar to exact 6 nav items + Marketplace/Developers/Track routes, exact labels/casing/icons/active gradients/terminal brackets/footer.
- Replaced invented palette/radii/font sizes with v1.6.0 ThemeInjector tokens and rem scaling (`fontSize: 18` reproduces reference dimensions).
- Replaced invented player dock with exact 3-column Glass/Terminal dock including Lyrics/Full/Volume controls and real playback; removed fake Home stats/placeholder cards.
- Added frameless 8-direction edge/corner resize hit-zones (`window::drag_resize`) with cursor feedback, disabled while maximized or in Full Mode; titlebar drag + double-click maximize/restore.
- Added test-only env hooks `AURORA_START_ROUTE`, `AURORA_SHOW_ONBOARDING`, `AURORA_PLAY`, `AURORA_SEARCH_QUERY`, `AURORA_SEARCH_EXTERNAL`, `AURORA_OPEN_LYRICS`, `AURORA_FULL_MODE`, `AURORA_SHOW_INSTALLER`, `AURORA_OPEN_SETTINGS`, `AURORA_OPEN_PLAYLISTS`, `AURORA_OPEN_MARKETPLACE`, `AURORA_OPEN_TRACK` for side-by-side smoke capture (no effect unless explicitly set).
