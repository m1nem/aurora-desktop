# AuroraMP Plugins

AuroraMP has one shared plugin directory for desktop and Android:

```text
plugins/
  <plugin-id>/
    plugin.json
    assets/          # optional safe, relative assets
```

`build.rs` scans every `plugins/<id>/plugin.json` at build time, validates it,
and embeds a registry into both the desktop binary and the Android APK. A
reviewed plugin dropped into this directory appears in **Marketplace → Plugins**
on both platforms after a normal rebuild — no edits across the app are needed
for declarative plugins. Folders starting with `_` or `.` and files other than
`plugin.json` (such as `plugins/_template/plugin.json.template`) are ignored.

## Manifest schema (`plugin.json`)

```json
{
  "schema": 1,
  "id": "my-plugin",
  "name": "My Plugin",
  "version": "1.0.0",
  "author": "Your name",
  "description": "What the plugin adds to AuroraMP.",
  "type": "declarative",
  "entry": "",
  "platforms": ["desktop", "android"],
  "defaultEnabled": false,
  "capabilities": ["community"],
  "settings": [
    { "key": "feature", "label": "Enable feature", "kind": "toggle" }
  ],
  "actions": [],
  "assets": []
}
```

| Field | Notes |
| --- | --- |
| `schema` | Must be `1`. |
| `id` | Lowercase letters/digits/`-`/`_`, 2–64 chars. Must match the folder name. |
| `name`, `version`, `author`, `description` | Required metadata shown in Marketplace. |
| `type` | `builtin` for first-party/native modules, `declarative` for portable manifest-only plugins. |
| `entry` | For `builtin`: a reviewed built-in entry (`builtin:yt-dlp`, `builtin:discord`, `builtin:lyrics-overlay`, `builtin:equalizer`). For `declarative`: empty or a relative path under `assets/`. |
| `platforms` | Non-empty subset of `desktop`, `android`. Desktop-only plugins are hidden on Android. |
| `defaultEnabled` | Initial state for declarative plugins. Built-ins map to their existing preference flag. |
| `capabilities` | Short safe tags shown in Marketplace (`external-downloads`, `lyrics-lookup`, etc.). |
| `settings` | Declared settings with safe keys/labels/kinds. |
| `actions` | Declared actions with safe ids/labels/kinds. |
| `assets` | Optional relative paths under `assets/`. Absolute paths, `..`, backslashes, and drive prefixes are rejected. |

Validation happens during `build.rs` and again in `src/plugin_manifest.rs`; a
malformed manifest fails the desktop/Android build instead of silently
disappearing. Host tests live in `src/plugins.rs`:

```bash
cargo test --lib plugins::tests
```

## Cross-platform workflow

1. Copy `plugins/_template/plugin.json.template` to `plugins/<id>/plugin.json`.
2. Set `type: "declarative"` and declare `platforms: ["desktop", "android"]`.
   Enable/disable state is stored in `communityPlugins` in the local settings
   store and works identically on PC and Android.
3. If the plugin needs a native feature, it must be implemented in Rust as an
   audited built-in entry (`type: "builtin"` + a new `builtin:*` id registered
   in `src/plugin_manifest.rs`) so both platforms compile the same reviewed
   code. Native `.so`/`.dll` plugins and a JavaScript sandbox are intentionally
   not supported; the old WebView HTML/JS plugin runtime is not executed.
4. Desktop-only integrations (for example Discord Rich Presence) must declare
   `"platforms": ["desktop"]` and tag `desktop-only` in `capabilities`. Android
   filters them out cleanly.
5. Build/test on PC (`cargo check --all-targets`, `cargo test --lib`) and on
   Android (`cargo ndk -t arm64-v8a -P 26 check --lib` + a debug APK build) to
   confirm the plugin appears in **Marketplace → Plugins** on both.

The bundled `yt-dlp` entry is the reference cross-platform built-in: its
`Install dependencies`, status, update, and remove controls live inside the
`yt-dlp` plugin card in **Marketplace → Plugins → yt-dlp** on both desktop and
Android. The base Android APK still ships zero `yt-dlp` or `ffmpeg` entries.

## Discord submission checklist

Submit in the AuroraMP Discord (`https://discord.gg/GTDb58kMGK`) with:

- [ ] Plugin folder (`plugins/<id>/plugin.json`, plus any `assets/`) zipped.
- [ ] Short description of what it does on desktop and Android.
- [ ] Confirmation that the manifest passes `cargo test --lib plugins::tests`.
- [ ] Platform list clearly marked if desktop-only.
- [ ] No secrets, binaries, network endpoints, or obfuscated code.
- [ ] For code-based plugins: the Rust source location/entry and test notes.

## Maintainer review flow

1. Audit the manifest and any assets/code manually; check IDs, paths, and
   platform support. Reject native libraries or unreviewed script runtimes.
2. Drop the approved folder into `plugins/<id>/` and run
   `cargo test --lib plugins::tests` (build-time validation also catches errors).
3. Rebuild desktop (`cargo build --release --locked`) and Android for both
   `arm64-v8a` and `armeabi-v7a`; the plugin appears automatically in
   Marketplace → Plugins on both platforms.
