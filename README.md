<p align="center">
  <img src="src/assets/icons/logo.svg" alt="AuroraMP logo" width="104" height="104" />
</p>

<h1 align="center">AuroraMP</h1>

<p align="center">
  <strong>A local-first, pure-Rust desktop music player with Liquid Glass, Audio Terminal, synced lyrics, and a reactive Full Mode.</strong>
</p>

<p align="center">
  <a href="https://ko-fi.com/m1nem">
    <img src="https://img.shields.io/badge/Ko--fi-Support%20me-FF5E5B?style=for-the-badge&logo=ko-fi&logoColor=white" alt="Support me on Ko-fi" />
  </a>
</p>

<p align="center">
  <a href="https://github.com/m1nem/aurora-desktop/releases"><img src="https://img.shields.io/github/v/release/m1nem/aurora-desktop?label=release&color=a78bfa" alt="Latest release" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/m1nem/aurora-desktop?color=22c55e" alt="License" /></a>
  <img src="https://img.shields.io/badge/Rust-1.88%2B-orange?logo=rust&logoColor=white" alt="Rust 1.88+" />
  <img src="https://img.shields.io/badge/UI-iced%200.14-5b8def" alt="iced 0.14" />
  <img src="https://img.shields.io/badge/GPU-wgpu-8b5cf6" alt="wgpu" />
  <img src="https://img.shields.io/badge/storage-SQLite-003b57?logo=sqlite&logoColor=white" alt="SQLite" />
  <img src="https://img.shields.io/badge/audio-rodio%20%2B%20symphonia-0f766e" alt="rodio + symphonia" />
  <img src="https://img.shields.io/badge/platforms-Linux%20%7C%20Windows%20%7C%20macOS-334155" alt="Linux | Windows | macOS" />
</p>

---

## Screenshots

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/home-glass.png" alt="AuroraMP Home in Liquid Glass mode" /><br />
      <sub><strong>Home</strong> — Liquid Glass</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/full-mode-lyrics.png" alt="AuroraMP Full Mode with synced lyrics" /><br />
      <sub><strong>Full Mode</strong> — synced lyrics &amp; reactive visuals</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/themes.png" alt="AuroraMP Theme Gallery with six themes" /><br />
      <sub><strong>Theme Gallery</strong> — six presets incl. light Paper Mono</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/terminal-mode.png" alt="AuroraMP Audio Terminal mode" /><br />
      <sub><strong>Audio Terminal</strong> — high-contrast classic mode</sub>
    </td>
  </tr>
</table>

## Features

- **Pure-Rust native engine** — one `iced` + `wgpu` binary with `rodio`/`symphonia` audio and SQLite persistence. No webview, Tauri runtime, Node.js, or bundled browser stack.
- **Two complete interfaces** — rounded frosted **Liquid Glass** and crisp monospace **Audio Terminal**, with six themes including the light **Paper Mono** palette, custom colors, and embedded fonts/icons.
- **Synced lyrics** — LRCLIB and Lyrics.ovh lookup with offline cache, gradient sweep highlighting, click-to-seek, candidate matching, and pure-Rust romanization for Japanese, Korean, Chinese, and Cyrillic lyrics.
- **Full Mode** — reactive cover outline, ambient aurora glow, audio-reactive waves, centered synced lyrics, and a dedicated transport strip.
- **Local library & playlists** — MP3/folder import, managed-file recovery, drag-and-drop, full-color artwork, sorting, **Liked** filter, Exportify CSV playlist import, remote YouTube Music matching, and CSV export.
- **Playback & queue** — 10-band equalizer, loudness normalization, shuffle/repeat including **Repeat One**, an **Up Next** queue drawer with reorder/remove/clear, sleep timer, and mouse-wheel seek/volume.
- **Desktop integrations** — MPRIS2/media keys, Discord Rich Presence, in-process Jam rooms, desktop entry registration, and an audio quality inspector.
- **Strictly local & offline-first** — zero accounts, zero 2FA, zero telemetry, and no background cloud dependency. External `yt-dlp` search/download is optional and opt-in.

## Installation

Prebuilt artifacts for **v1.7.0** are attached to the [GitHub Release](https://github.com/m1nem/aurora-desktop/releases/tag/v1.7.0).

### Arch Linux (`.pkg.tar.zst`)

```bash
curl -LO https://github.com/m1nem/aurora-desktop/releases/download/v1.7.0/auroramp-1.7.0-1-x86_64.pkg.tar.zst
sudo pacman -U auroramp-1.7.0-1-x86_64.pkg.tar.zst
```

The Arch package ships `/usr/bin/auroramp`, the desktop entry, SVG/PNG icons, AppStream metadata, and license.

### Debian / Ubuntu (`.deb`)

```bash
curl -LO https://github.com/m1nem/aurora-desktop/releases/download/v1.7.0/auroramp_1.7.0_amd64.deb
sudo apt install ./auroramp_1.7.0_amd64.deb
```

### Fedora / RPM (`.rpm`)

```bash
curl -LO https://github.com/m1nem/aurora-desktop/releases/download/v1.7.0/auroramp-1.7.0-1.x86_64.rpm
sudo dnf install ./auroramp-1.7.0-1.x86_64.rpm
```

### AppImage

```bash
curl -LO https://github.com/m1nem/aurora-desktop/releases/download/v1.7.0/auroramp-1.7.0-x86_64.AppImage
chmod +x auroramp-1.7.0-x86_64.AppImage
./auroramp-1.7.0-x86_64.AppImage
```

### Flatpak (`.flatpak` / `.flatpakref`)

```bash
# Single-file offline bundle
flatpak install --user ./AuroraMP-1.7.0-x86_64.flatpak
flatpak run app.auroramp.desktop

# Auto-updating OSTree repository
flatpak install --user ./app.auroramp.desktop.flatpakref
```

### Windows (`.zip`)

Download `auroramp-1.7.0-windows-x86_64.zip` from the release page, extract it, and run `auroramp.exe`.

### macOS (`.dmg` — Apple Silicon & Intel)

- Apple Silicon: `AuroraMP-1.7.0-aarch64.dmg`
- Intel: `AuroraMP-1.7.0-x86_64.dmg`

Open the DMG and drag **AuroraMP** into Applications.

### Build from source

Requires Rust **1.88+**, ALSA/PipeWire, and Vulkan (or set `ICED_BACKEND=tiny-skia`).

```bash
git clone https://github.com/m1nem/aurora-desktop.git
cd aurora-desktop
cargo build --release --locked
./target/release/aurora-native
```

```bash
cargo check --all-targets
cargo test --lib
```

## Changelog & Releases

- **All releases:** [github.com/m1nem/aurora-desktop/releases](https://github.com/m1nem/aurora-desktop/releases)
- **What changed in v1.7.0:** [v1.6.0...v1.7.0 compare](https://github.com/m1nem/aurora-desktop/compare/v1.6.0...v1.7.0)

## Support

If AuroraMP makes your desktop a little more enjoyable, you can support development on Ko-fi:

<p align="center">
  <a href="https://ko-fi.com/m1nem">
    <img src="https://img.shields.io/badge/Ko--fi-Support%20me-FF5E5B?style=for-the-badge&logo=ko-fi&logoColor=white" alt="Support me on Ko-fi" />
  </a>
</p>

<p align="center">
  <a href="https://ko-fi.com/m1nem">ko-fi.com/m1nem</a>
</p>

## License

MIT — see [LICENSE](LICENSE).
