<p align="center">
  <img src="src/assets/icons/logo.svg" alt="AuroraMP logo" width="104" height="104" />
</p>

<h1 align="center">AuroraMP</h1>

<p align="center">
  <strong>A local-first, pure-Rust music player for desktop and Android — Liquid Glass, Audio Terminal, synced lyrics, PIN-free LAN PC Remote, and a reactive Full Mode.</strong>
</p>

<p align="center">
  <a href="https://github.com/m1nem/auroramp/releases"><img src="https://img.shields.io/github/v/release/m1nem/auroramp?label=release&color=a78bfa" alt="Latest release" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/m1nem/auroramp?color=22c55e" alt="License" /></a>
  <img src="https://img.shields.io/badge/Rust-1.88%2B-orange?logo=rust&logoColor=white" alt="Rust 1.88+" />
  <img src="https://img.shields.io/badge/UI-iced%200.14-5b8def" alt="iced 0.14" />
  <img src="https://img.shields.io/badge/GPU-wgpu-8b5cf6" alt="wgpu" />
  <img src="https://img.shields.io/badge/storage-SQLite-003b57?logo=sqlite&logoColor=white" alt="SQLite" />
  <img src="https://img.shields.io/badge/audio-rodio%20%2B%20symphonia-0f766e" alt="rodio + symphonia" />
  <img src="https://img.shields.io/badge/platforms-Linux%20%7C%20Windows%20%7C%20macOS%20%7C%20Android-334155" alt="Linux | Windows | macOS | Android" />
  <a href="https://ko-fi.com/m1nem"><img src="https://img.shields.io/badge/Ko--fi-Support%20me-FF5E5B?style=flat-square&logo=ko-fi&logoColor=white" alt="Support me on Ko-fi" /></a>
</p>

<p align="center">
  <a href="#screenshots">Screenshots</a> ·
  <a href="#android-app">Android</a> ·
  <a href="#features">Features</a> ·
  <a href="#plugins--community">Plugins</a> ·
  <a href="#installation">Install</a> ·
  <a href="#build-from-source">Build</a> ·
  <a href="#changelog--releases">Changelog</a>
</p>

---

## Screenshots

<p align="center">
  <img src="docs/screenshots/desktop-home.png" alt="AuroraMP desktop Home in Liquid Glass with the Ultraviolet theme" width="100%" />
  <br />
  <sub><strong>Desktop — Liquid Glass (Ultraviolet)</strong> · real library, 82 indexed tracks, 6 playlists</sub>
</p>

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/full-mode-lyrics-original.png" alt="AuroraMP Full Mode with original Japanese synced lyrics" /><br />
      <sub><strong>Full Mode</strong> — synced lyrics, original Japanese</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/full-mode-lyrics-romanized.png" alt="AuroraMP Full Mode with romanized synced lyrics" /><br />
      <sub><strong>Full Mode</strong> — synced lyrics, romanized</sub>
    </td>
  </tr>
</table>

### Desktop Marketplace & plugins

<p align="center">
  <img src="docs/screenshots/desktop-marketplace.png" alt="AuroraMP desktop Marketplace Plugins tab with yt-dlp dependencies, Jam Sessions, and Community Plugins" width="100%" />
  <br />
  <sub><strong>Marketplace → Plugins</strong> — yt-dlp dependencies, Jam Sessions (WIP), and community plugin submissions</sub>
</p>

### Android app

The same Rust/iced engine on **Android 8.0+** (`minSdk 26`), shown here in **Liquid Glass — Ultraviolet** with the local library, playlists, Marketplace, and PIN-free LAN PC Remote.

<table>
  <tr>
    <td width="33%" align="center">
      <img src="docs/screenshots/android-library.png" alt="AuroraMP Android Library in Liquid Glass with local tracks and covers" width="100%" /><br />
      <sub><strong>Library</strong> — local tracks, embedded covers, play state</sub>
    </td>
    <td width="33%" align="center">
      <img src="docs/screenshots/android-now-playing.png" alt="AuroraMP Android full-screen Now Playing via PC Remote with cover, controls, and synced PC lyrics" width="100%" /><br />
      <sub><strong>Now Playing</strong> — full-screen PC Remote transport with synced PC lyrics</sub>
    </td>
    <td width="33%" align="center">
      <img src="docs/screenshots/android-pc-remote.png" alt="AuroraMP Android Library connected to the desktop over LAN with Playing on m1nem-artix mini-player controls" width="100%" /><br />
      <sub><strong>PC Remote</strong> — LAN discovery and <code>Playing on m1nem-artix</code> mini-player</sub>
    </td>
  </tr>
  <tr>
    <td width="33%" align="center">
      <img src="docs/screenshots/android-playlists.png" alt="AuroraMP Android Playlists screen with imported Exportify playlists and local tracks" width="100%" /><br />
      <sub><strong>Playlists</strong> — imported Exportify collections with local tracks</sub>
    </td>
    <td width="33%" align="center">
      <img src="docs/screenshots/android-marketplace.png" alt="AuroraMP Android Marketplace Plugins tab with Equalizer, Lyrics Overlay, and yt-dlp cards" width="100%" /><br />
      <sub><strong>Marketplace</strong> — cross-platform plugin cards and yt-dlp installer</sub>
    </td>
    <td width="33%" align="center">
      <img src="docs/screenshots/android-audio-terminal.png" alt="AuroraMP Android Marketplace in Audio Terminal style with the Ultraviolet theme" width="100%" /><br />
      <sub><strong>Audio Terminal</strong> — Ultraviolet monospace interface</sub>
    </td>
  </tr>
</table>

<details>
<summary><strong>Six themes, two interfaces</strong> (click to expand all 12 screenshots)</summary>

Every theme is available in both **Liquid Glass** and **Audio Terminal**:

| Liquid Glass | Audio Terminal |
| :---: | :---: |
| <img src="docs/screenshots/theme-green-phosphor-glass.png" alt="Green Phosphor theme in Liquid Glass mode" /><br /><sub><strong>Green Phosphor</strong> — Liquid Glass</sub> | <img src="docs/screenshots/theme-green-phosphor-terminal.png" alt="Green Phosphor theme in Audio Terminal mode" /><br /><sub><strong>Green Phosphor</strong> — Audio Terminal</sub> |
| <img src="docs/screenshots/theme-cool-monospace-glass.png" alt="Cool Monospace theme in Liquid Glass mode" /><br /><sub><strong>Cool Monospace</strong> — Liquid Glass</sub> | <img src="docs/screenshots/theme-cool-monospace-terminal.png" alt="Cool Monospace theme in Audio Terminal mode" /><br /><sub><strong>Cool Monospace</strong> — Audio Terminal</sub> |
| <img src="docs/screenshots/theme-amber-crt-glass.png" alt="Amber CRT theme in Liquid Glass mode" /><br /><sub><strong>Amber CRT</strong> — Liquid Glass</sub> | <img src="docs/screenshots/theme-amber-crt-terminal.png" alt="Amber CRT theme in Audio Terminal mode" /><br /><sub><strong>Amber CRT</strong> — Audio Terminal</sub> |
| <img src="docs/screenshots/theme-crimson-night-glass.png" alt="Crimson Night theme in Liquid Glass mode" /><br /><sub><strong>Crimson Night</strong> — Liquid Glass</sub> | <img src="docs/screenshots/theme-crimson-night-terminal.png" alt="Crimson Night theme in Audio Terminal mode" /><br /><sub><strong>Crimson Night</strong> — Audio Terminal</sub> |
| <img src="docs/screenshots/theme-ultraviolet-glass.png" alt="Ultraviolet theme in Liquid Glass mode" /><br /><sub><strong>Ultraviolet</strong> — Liquid Glass</sub> | <img src="docs/screenshots/theme-ultraviolet-terminal.png" alt="Ultraviolet theme in Audio Terminal mode" /><br /><sub><strong>Ultraviolet</strong> — Audio Terminal</sub> |
| <img src="docs/screenshots/theme-paper-mono-glass.png" alt="Paper Mono theme in Liquid Glass mode" /><br /><sub><strong>Paper Mono</strong> — Liquid Glass</sub> | <img src="docs/screenshots/theme-paper-mono-terminal.png" alt="Paper Mono theme in Audio Terminal mode" /><br /><sub><strong>Paper Mono</strong> — Audio Terminal</sub> |

</details>

---

## Features

### Core & playback

- **Pure-Rust native engine** — one `iced` 0.14 + `wgpu` binary with `rodio`/`symphonia` audio and SQLite persistence via `SQLx`. No webview, Tauri runtime, Node.js, or bundled browser stack.
- **Two complete interfaces** — frosted **Liquid Glass** and crisp monospace **Audio Terminal**, six themes including the light **Paper Mono** palette, custom accent colors, embedded fonts/icons, and smooth route/overlay animations.
- **Synced lyrics & romanization** — LRCLIB and Lyrics.ovh lookup with offline cache, candidate matching, continuous gradient sweep highlighting, click-to-seek, and pure-Rust romanization for Japanese, Korean, Chinese, and Cyrillic lyrics.
- **Full Mode** — reactive cover outline, ambient aurora glow, audio-reactive waves, centered synced lyrics, and a dedicated transport strip.
- **Local library & playlists** — MP3/folder import, drag-and-drop, managed-file recovery, full-color embedded artwork, sorting, **Liked** filter, Exportify CSV playlist import/export with remote YouTube Music matching, and playlist-scoped queue and repeat boundaries.
- **Playback & queue** — 10-band equalizer with presets, RMS-based loudness normalization, shuffle/repeat including **Repeat One**, an **Up Next** queue drawer with reorder/remove/clear, sleep timer (15/30/45/60 min or end of track), and mouse-wheel seek/volume.
- **Cover cache & What's New** — persistent album-cover cache with a Settings toggle, usage stats and clear controls, plus an in-app What's New popup for each release.

### Cross-platform, remote & plugins

- **LAN PC Remote** — PIN-free local Wi-Fi control with auto-discovery and OS hostname broadcast; stream desktop playback, upload local audio, send remote playlist payloads, route hardware volume keys, and follow the desktop's synced active-track highlight.
- **Android app** — the same Rust/iced engine for **Android 8.0+ (`minSdk 26`)**, targeting SDK 37, with release APKs for `arm64-v8a` and `armeabi-v7a`. Includes Liquid Glass and Audio Terminal, smooth overlay animations and swipe-down dismiss, CJK/Cyrillic/Greek/extended-Latin system font fallback, MediaSession/OneUI media controls, offline library, Playlists, Marketplace, cover cache toggle, and What's New.
- **Marketplace & shared `plugins/` system** — bundled modules plus declarative `plugins/<id>/plugin.json` manifests embedded into both desktop and Android at build time; install or update `yt-dlp` runtime dependencies directly inside **Marketplace → Plugins → yt-dlp**.
- **Desktop integrations** — MPRIS2 and native OS media controls, desktop entry registration, audio quality inspector, Discord Rich Presence (desktop-only plugin), and in-process Jam sessions (WIP) with room IDs and Discord Listen Along links.
- **Offline-first & private** — no accounts, no telemetry, and no background cloud dependency. External `yt-dlp` search/download is optional and opt-in, and base Android APKs ship **0** `yt-dlp`/`ffmpeg` entries.

---

## Plugins & Community

AuroraMP uses one shared plugin directory for desktop and Android:

```text
plugins/
  <plugin-id>/
    plugin.json
    assets/          # optional safe, relative assets
```

`build.rs` validates every `plugins/<id>/plugin.json` at build time and embeds the registry into both the desktop binary and the Android APK, so a reviewed plugin appears in **Marketplace → Plugins** on both platforms after a normal rebuild.

- **Bundled today:** Equalizer, Lyrics Overlay, YouTube Downloader (`yt-dlp`), and desktop-only Discord Rich Presence.
- **Declarative plugins** are portable manifest-only metadata, settings, and actions with optional relative assets and an explicit `platforms` list (`desktop`, `android`).
- **Native features** must be implemented in Rust as an audited `builtin:*` entry; unreviewed `.so`/`.dll` libraries and the old WebView HTML/JS runtime are not loaded.
- **Desktop-only modules** declare `"platforms": ["desktop"]` and a `desktop-only` capability tag, so Android filters them out cleanly.
- **Submission flow:** share a zipped plugin folder in the [AuroraMP Discord](https://discord.gg/GTDb58kMGK) → maintainer review and manifest tests → approved folder added under `plugins/<id>/` → desktop and Android rebuilt for both ABIs.

Read the manifest schema, validation rules, and submission checklist in [`plugins/README.md`](plugins/README.md).

---

## Installation

### Option 1: One-line installer (Recommended — Linux & macOS)

```bash
curl -fsSL https://raw.githubusercontent.com/m1nem/auroramp/main/install.sh | sh
```

The installer automatically fetches the latest GitHub release, handles upgrades cleanly (including `pacman -U` in-place replacement and uninstall-before-install on `rpm-ostree` and traditional RPM distros), and works across init systems (`systemd`, `dinit`, `runit`, `s6`, `openrc`, `sysvinit`, `shepherd` — zero `systemd` dependency, with `sudo`/`doas` support). It provides Flatpak, AppImage, and portable tarball fallbacks on other Linux distros and installs macOS DMGs on Apple Silicon and Intel (including Rosetta shells).

**Flags:** `--dry-run` · `--tag <tag>` · `--method <auto|pacman|deb|rpm|rpm-ostree|flatpak|appimage|tarball|dmg>` · `--yes` / `-y` · `--uninstall` · `--help`

> Windows is not supported by `install.sh`; download `setup.exe` from [Releases](https://github.com/m1nem/auroramp/releases/latest).

Prefer a manual install? The sections below list every published **v1.8.0** asset and per-distro install command.

Prebuilt artifacts for **v1.8.0** are attached to the [GitHub Release](https://github.com/m1nem/auroramp/releases/tag/v1.8.0).

| Platform | Format | Artifact |
| --- | --- | --- |
| Linux — Arch | `.pkg.tar.zst` | [`auroramp-1.8.0-1-x86_64.pkg.tar.zst`](https://github.com/m1nem/auroramp/releases/download/v1.8.0/auroramp-1.8.0-1-x86_64.pkg.tar.zst) |
| Linux — Debian/Ubuntu | `.deb` | [`auroramp_1.8.0_amd64.deb`](https://github.com/m1nem/auroramp/releases/download/v1.8.0/auroramp_1.8.0_amd64.deb) |
| Linux — Fedora/Bazzite | `.rpm` | [`auroramp-1.8.0-1.x86_64.rpm`](https://github.com/m1nem/auroramp/releases/download/v1.8.0/auroramp-1.8.0-1.x86_64.rpm) |
| Linux — portable | `.AppImage` | [`auroramp-1.8.0-x86_64.AppImage`](https://github.com/m1nem/auroramp/releases/download/v1.8.0/auroramp-1.8.0-x86_64.AppImage) |
| Linux — portable | `.tar.gz` | [`auroramp-1.8.0-linux-x86_64.tar.gz`](https://github.com/m1nem/auroramp/releases/download/v1.8.0/auroramp-1.8.0-linux-x86_64.tar.gz) |
| Linux — Flatpak | `.flatpak` | [`AuroraMP-1.8.0-x86_64.flatpak`](https://github.com/m1nem/auroramp/releases/download/v1.8.0/AuroraMP-1.8.0-x86_64.flatpak) |
| Linux — Flatpak repo | `.flatpakref` | [`app.auroramp.desktop.flatpakref`](https://github.com/m1nem/auroramp/releases/download/v1.8.0/app.auroramp.desktop.flatpakref) |
| Windows | Installer `.exe` | [`auroramp-1.8.0-windows-x86_64-setup.exe`](https://github.com/m1nem/auroramp/releases/download/v1.8.0/auroramp-1.8.0-windows-x86_64-setup.exe) |
| macOS — Apple Silicon | `.dmg` (`aarch64`) | [`AuroraMP-1.8.0-aarch64.dmg`](https://github.com/m1nem/auroramp/releases/download/v1.8.0/AuroraMP-1.8.0-aarch64.dmg) |
| macOS — Intel | `.dmg` (`x86_64`) | [`AuroraMP-1.8.0-x86_64.dmg`](https://github.com/m1nem/auroramp/releases/download/v1.8.0/AuroraMP-1.8.0-x86_64.dmg) |
| Android — modern phones | `.apk` (`arm64-v8a`) | [`AuroraMP-1.8.0-android-arm64-v8a.apk`](https://github.com/m1nem/auroramp/releases/download/v1.8.0/AuroraMP-1.8.0-android-arm64-v8a.apk) |
| Android — older 32-bit devices | `.apk` (`armeabi-v7a`) | [`AuroraMP-1.8.0-android-armeabi-v7a.apk`](https://github.com/m1nem/auroramp/releases/download/v1.8.0/AuroraMP-1.8.0-android-armeabi-v7a.apk) |

### Arch Linux (`.pkg.tar.zst`)

```bash
curl -LO https://github.com/m1nem/auroramp/releases/download/v1.8.0/auroramp-1.8.0-1-x86_64.pkg.tar.zst
sudo pacman -U auroramp-1.8.0-1-x86_64.pkg.tar.zst
```

The Arch package ships `/usr/bin/auroramp`, the desktop entry, SVG/PNG icons, AppStream metadata, and license.

### Debian / Ubuntu (`.deb`)

```bash
curl -LO https://github.com/m1nem/auroramp/releases/download/v1.8.0/auroramp_1.8.0_amd64.deb
sudo apt install ./auroramp_1.8.0_amd64.deb
```

### Fedora / Bazzite (`.rpm`)

```bash
curl -LO https://github.com/m1nem/auroramp/releases/download/v1.8.0/auroramp-1.8.0-1.x86_64.rpm
sudo dnf install ./auroramp-1.8.0-1.x86_64.rpm
# Fedora Atomic / Bazzite (rpm-ostree):
# sudo rpm-ostree install ./auroramp-1.8.0-1.x86_64.rpm
# Uninstall with the canonical package name: sudo rpm-ostree uninstall auroramp
```

### AppImage

```bash
curl -LO https://github.com/m1nem/auroramp/releases/download/v1.8.0/auroramp-1.8.0-x86_64.AppImage
chmod +x auroramp-1.8.0-x86_64.AppImage
./auroramp-1.8.0-x86_64.AppImage
```

### Linux tarball

```bash
curl -LO https://github.com/m1nem/auroramp/releases/download/v1.8.0/auroramp-1.8.0-linux-x86_64.tar.gz
tar -xzf auroramp-1.8.0-linux-x86_64.tar.gz
./auroramp-linux-x86_64/auroramp
```

### Flatpak (`.flatpak` / `.flatpakref`)

```bash
# Single-file offline bundle
curl -LO https://github.com/m1nem/auroramp/releases/download/v1.8.0/AuroraMP-1.8.0-x86_64.flatpak
flatpak install --user ./AuroraMP-1.8.0-x86_64.flatpak
flatpak run app.auroramp.desktop

# Auto-updating OSTree repository
curl -LO https://github.com/m1nem/auroramp/releases/download/v1.8.0/app.auroramp.desktop.flatpakref
flatpak install --user ./app.auroramp.desktop.flatpakref
```

### Windows (installer `.exe`)

Download the Inno Setup installer [`auroramp-1.8.0-windows-x86_64-setup.exe`](https://github.com/m1nem/auroramp/releases/download/v1.8.0/auroramp-1.8.0-windows-x86_64-setup.exe) and run it. It installs AuroraMP with the desktop shortcut and uninstaller.

### macOS (`.dmg` — Apple Silicon & Intel)

- Apple Silicon: [`AuroraMP-1.8.0-aarch64.dmg`](https://github.com/m1nem/auroramp/releases/download/v1.8.0/AuroraMP-1.8.0-aarch64.dmg)
- Intel: [`AuroraMP-1.8.0-x86_64.dmg`](https://github.com/m1nem/auroramp/releases/download/v1.8.0/AuroraMP-1.8.0-x86_64.dmg)

Open the matching DMG and drag **AuroraMP** into Applications.

### Android (`arm64-v8a` / `armeabi-v7a`)

```bash
# Modern phones (64-bit)
curl -LO https://github.com/m1nem/auroramp/releases/download/v1.8.0/AuroraMP-1.8.0-android-arm64-v8a.apk
adb install -r AuroraMP-1.8.0-android-arm64-v8a.apk

# Older 32-bit devices
curl -LO https://github.com/m1nem/auroramp/releases/download/v1.8.0/AuroraMP-1.8.0-android-armeabi-v7a.apk
adb install -r AuroraMP-1.8.0-android-armeabi-v7a.apk
```

- Use **`arm64-v8a`** on modern phones and **`armeabi-v7a`** on older 32-bit devices.
- The app supports **Android 8.0+** (`minSdk 26`).
- Base APKs contain **no bundled `yt-dlp` or `ffmpeg`**. Install the verified runtime dependencies from **Marketplace → Plugins → yt-dlp** when you want optional YouTube search/downloads.
- Release APKs are signed with the permanent AuroraMP release key, so future release builds install in place and preserve app data (playlists, library, and settings). A one-time uninstall/reinstall is only needed when switching from a locally built debug APK to the release-signed APK.

---

## Build from source

<details>
<summary><strong>Build and test locally</strong> (Rust 1.88+, edition 2024)</summary>

Requires Rust **1.88+**, ALSA/PipeWire, and Vulkan.

```bash
git clone https://github.com/m1nem/auroramp.git
cd auroramp
cargo build --release --locked
./target/release/aurora-native
```

The Cargo binary target is `aurora-native`; packaged Linux installs expose it as `/usr/bin/auroramp`. Useful checks:

```bash
cargo check --all-targets
cargo test --lib
```

Android builds use Chaquopy Python **3.11** and per-ABI Gradle builds via `-PauroraAbi=arm64-v8a` or `-PauroraAbi=armeabi-v7a`.

</details>

---

## Changelog & Releases

- **All releases:** [github.com/m1nem/auroramp/releases](https://github.com/m1nem/auroramp/releases)
- **What changed in v1.8.0:** [v1.7.0...v1.8.0 compare](https://github.com/m1nem/auroramp/compare/v1.7.0...v1.8.0)

---

## Support

If AuroraMP makes your desktop or phone a little more enjoyable, you can support development on Ko-fi: [ko-fi.com/m1nem](https://ko-fi.com/m1nem).

---

## License

MIT — see [LICENSE](LICENSE).
