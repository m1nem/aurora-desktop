# AURORA DESKTOP — OVERHAUL PROGRESS

## Original Implementation Roadmap (Historical Numbering)

1. **Stage 1 - Windows audio playback repair** *(completed)*
2. **Stage 2 - Audio output device management** *(completed)*
3. **Stage 3 - Real DSP equalizer** *(completed)*
4. **Stage 4 - Per-device audio profiles** *(not completed)*
5. **Stage 5 - Windows yt-dlp repair** *(implementation updated in requested Stage 9; Windows runtime verification pending)*
6. **Stage 6 - Lyrics romanization and transliteration** *(completed as requested Stage 8)*
7. **Stage 7 - Window title bar options** *(completed by the user-designated Stage 5 follow-up)*
8. **Stage 8 - First-launch onboarding** *(completed as requested Stage 6)*
9. **Stage 9 - Full Mode audio visualization** *(completed as requested Stage 7)*
10. **Stage 10 - Final integration and cross-platform verification** *(automated Linux checks complete; manual/cross-platform verification pending)*

## Completed Stages

- **Stage 1 - Windows audio playback repair**
- **Stage 2 - Audio output device management**
- **Stage 3 - Real DSP equalizer**
- **Stage 6 - Lyrics romanization and transliteration** *(completed as requested Stage 8)*
- **Stage 7 - Window title bar options** *(completed as the requested Stage 5 task)*
- **Stage 8 - First-launch onboarding** *(completed as the requested Stage 6 task)*
- **Stage 9 - Full Mode audio visualization** *(completed as the requested Stage 7 task)*
- **Stage 8.1 - Romanized lyric synchronization and persistent display preference**

## Current Stage

- The requested Stage 9 final release implementation has been carried out. See the Stage 9 entry below for completed work and release blockers; do not start additional development stages without explicit direction.

## Remaining Stages

- Historical Stage 4 per-device audio profiles remain unimplemented; they were not specified in the detailed Stage 9 acceptance criteria and need an explicit scope decision before being added.
- Stage 9 release blockers and manual verification items are listed in the Stage 9 entry below. Windows/macOS compilation and runtime verification remain unavailable on this Linux host.

## Important Architectural Discoveries

- **Stack**: Tauri v2 (`tauri = 2`, `protocol-asset` enabled), Rust backend (`edition = "2024"`, `sqlx` SQLite, `rodio = 0.20.1` -> `cpal = 0.15.3`, `symphonia = 0.5.5`, `lofty = 0.25`), React 19 + TypeScript + Vite 8 + Zustand 5 frontend (`HashRouter`, `next/navigation` & `next/link` shims).
- **Audio Pipeline**:
  - Frontend `Player.tsx`, `NowPlayingScreen.tsx`, and `LyricsView.tsx` interact with `nativeAudio` (`src/lib/nativeAudio.ts`), which presents an `HTMLAudioElement`-compatible interface.
  - Local files (`filePath`, `asset://localhost/...`, `http(s)://asset.localhost/...`, `/api/media/...`, `file://...`) route to Rust Tauri commands (`audio_play`, `audio_pause`, `audio_resume`, `audio_stop`, `audio_seek`, `audio_set_volume`, `audio_get_state`). Remote `http(s)://`, `blob:`, and `data:` URLs use browser `<audio>` fallback.
  - **DSP equalizer**: decoded `f32` samples pass through 10 cascaded peaking biquads (31 Hz–16 kHz) in `PlaybackSource` before entering the shared dynamic mixer. Per-channel filter states preserve stereo separation. A shared atomic settings block carries per-band gains and enable state from Tauri; the source refreshes targets periodically and smooths gain/bypass transitions without callback locks or allocations. All selected, fallback, and recovered output streams use the same source path.
  - **Root causes fixed in Stage 1**:
    1. **Windows path & URL corruption**: `nativeAudio.ts::decodeFileUrlToPath` failed when `convertFileSrc` encoded Windows backslashes (`%5C` -> `/C:\...`). `audio_engine.rs::normalize_path` unconditionally prepended `/` to `asset://localhost/` and `http://asset.localhost/` paths, omitted `https://asset.localhost/`, and broke Windows drive/UNC/verbatim paths.
    2. **Silent CPAL/WASAPI stream termination & `try_seek` deadlock**: `rodio::OutputStream::try_default()` terminated the CPAL WASAPI thread on stream errors without notifying `audio_engine.rs`, leaving `Sink::try_seek()` blocked indefinitely on `feedback.recv()`. Replaced with custom `AudioOutput` (`cpal` + `rodio::dynamic_mixer`) tracking `stream_alive` and automatically recovering onto a working output device.
    3. **`rodio 0.20.1` `SymphoniaDecoder` bugs**: `total_duration()` used `(1f64 / frac) as u32`, `refine_position()` panicked on `required_ts - actual_ts` underflow, `decoder.reset()` was missing on seek, and `Decoder::new` passed no extension hint. Replaced with `SymphoniaSource` (decoding directly to `f32`, extension-hinted probing with unhinted fallback, `lofty` + fixed `Time` duration calculation, `saturating_sub`, `decoder.reset()`, `track_id` filtering, and `SeekMode::Coarse` fallback).
    4. **Frontend sync & race bugs**: `Player.tsx` track-switch `playNonce`/`isPlaying` effects fired against the previous track's `src` before async resolution finished; `nativeAudio.ts` suffered poll-overwrite races while scrubbing, silent command failures, and seeking to `duration` when replaying after `ended`.
    5. **Upload/picker gaps**: `is_audio_upload` in `src-tauri/src/media/mime.rs` and `<input accept>` in `ImportButton.tsx` missed `aac`, `oga`, `opus`, `webm`, and temporary `URL.createObjectURL` handles were leaked on successful upload.
- **Upcoming Stage Touchpoints**:
  - `src-tauri/src/discord/mod.rs` currently only implements Unix domain sockets (`#[cfg(unix)]`).
  - `src-tauri/src/media/ytdlp.rs` has `AURORA_FIX_YTDLP_NO_SILENT_DL_V1` disabling `download_binary` — Stage 5 will address Windows `yt-dlp`.
  - The Equalizer plugin enable flag and its dedicated Marketplace settings view both update the native DSP command; EQ controls no longer appear in general Settings.
  - `src-tauri/tauri.conf.json` keeps `"decorations": false` as the custom-titlebar default; `core:window:allow-set-decorations` enables runtime native/custom switching, and `AppShell.tsx` synchronizes the persisted mode while ensuring only one title bar is shown.

## Files Modified During Each Stage

### Stage 1
- `src-tauri/Cargo.toml`
- `src-tauri/src/audio_engine.rs`
- `src-tauri/src/media/mime.rs`
- `src/lib/nativeAudio.ts`
- `src/components/Player.tsx`
- `src/components/ImportButton.tsx`
- `AURORA_OVERHAUL_PROGRESS.md`

### Stage 2
- `src-tauri/src/audio_engine.rs`
- `src-tauri/src/lib.rs`
- `src/lib/nativeAudio.ts`
- `src/store/useSettingsStore.ts`
- `src/pages/SettingsPage.tsx`
- `AURORA_OVERHAUL_PROGRESS.md`

### Stage 2 playback regression follow-up
- `src-tauri/src/audio_engine.rs`
- `AURORA_OVERHAUL_PROGRESS.md`

### Stage 3
- `src-tauri/src/audio_dsp.rs`
- `src-tauri/src/audio_engine.rs`
- `src-tauri/src/lib.rs`
- `src-tauri/src/plugins/mod.rs`
- `src/lib/equalizer.ts`
- `src/lib/nativeAudio.ts`
- `src/lib/plugins.ts`
- `src/store/useSettingsStore.ts`
- `src/components/Player.tsx`
- `src/pages/SettingsPage.tsx`
- `AURORA_OVERHAUL_PROGRESS.md`

### Stage 3 follow-up — output startup persistence and Equalizer UX
- `src-tauri/src/audio_engine.rs`
- `src/lib/nativeAudio.ts`
- `src/lib/equalizer.ts`
- `src/lib/plugins.ts`
- `src/store/useSettingsStore.ts`
- `src/pages/SettingsPage.tsx`
- `src/pages/MarketplacePage.tsx`
- `src/components/EqualizerSettingsModal.tsx`
- `AURORA_OVERHAUL_PROGRESS.md`

### Requested Stage 5 — custom/native window title bar
- `src-tauri/capabilities/default.json`
- `src/components/TitleBar.tsx`
- `src/components/AppShell.tsx`
- `src/pages/SettingsPage.tsx`
- `src/store/useSettingsStore.ts`
- `src/lib/windowDecorations.ts`
- `AURORA_OVERHAUL_PROGRESS.md`

### Requested Stage 8 — lyrics script detection and romanization
- `package.json`, `package-lock.json`, `pnpm-lock.yaml`
- `src/components/LyricsView.tsx`
- Added `src/lib/lyricsRomanization.js` and `tests/lyricsRomanization.test.mjs`
- `AURORA_OVERHAUL_PROGRESS.md`

## Dependencies Added or Removed

### Stage 1
- `src-tauri/Cargo.toml` & `src-tauri/Cargo.lock`: Added direct dependency `symphonia = { version = "0.5", default-features = false, features = ["mp3", "aac", "flac", "isomp4", "vorbis", "wav", "pcm", "adpcm"] }`. This crate (`0.5.5`) and these features were already locked in `src-tauri/Cargo.lock` via `rodio`'s `symphonia-all` feature (`Cargo.lock` gained the direct `"symphonia"` entry under `aurora`).

### Stage 2
- No new Rust or npm dependencies. Device discovery and selection use the existing `cpal` API through `rodio`.

### Stage 3
- No new dependencies. Biquad DSP uses native Rust floating-point operations and atomics.

### Requested Stage 8
- Added offline `kuromojin` + `wanakana` for dictionary-based Japanese Hepburn romanization, `pinyin-pro` for tone-marked Chinese Pinyin, `koroman` for Korean Revised Romanization, `cyrillic-romanization` for language-specific Cyrillic systems, and `franc-min` for contextual language detection.
- The Kuromojin dictionary is bundled locally (~4.8 MB) and loaded only when Japanese romanization is requested; romanization does not call external services.

## Tests and Build Commands Executed

### Stage 1
- `rustfmt --edition 2024 --check src-tauri/src/audio_engine.rs src-tauri/src/media/mime.rs`: passed
- `cargo check --manifest-path src-tauri/Cargo.toml --offline`: passed (0 errors; 1 pre-existing manifest warning for unused `discord-rich-presence`)
- `cargo test --manifest-path src-tauri/Cargo.toml --offline`: 41 passed, 0 failed, 7 ignored (4 new `audio_engine::tests::*` unit tests added and passing)
- `npm run lint`: passed (0 errors, 34 pre-existing warnings)
- `npm run build` (`tsc -b && vite build`): passed

### Stage 2
- `cargo fmt --manifest-path src-tauri/Cargo.toml -- src-tauri/src/audio_engine.rs src-tauri/src/lib.rs`: passed
- `cargo check --manifest-path src-tauri/Cargo.toml --offline`: passed (only pre-existing unused `discord-rich-presence` manifest warning)
- `cargo test --manifest-path src-tauri/Cargo.toml --offline`: passed (41 passed, 0 failed, 7 ignored)
- `cargo test --manifest-path src-tauri/Cargo.toml --offline audio_engine::tests`: passed (5 passed, 1 CPAL-device test ignored by default)
- `npm run lint`: passed (0 errors; existing warning set remains)
- `npm run build`: passed

### Stage 2 playback regression follow-up
- Root cause: `SymphoniaSource::current_frame_len()` reported `Some(0)` after its current decoded packet was consumed. Rodio's `UniformSourceIterator` wraps mixer sources using this frame length; a zero-length packet boundary made it repeatedly reinitialize a zero-length read instead of calling the decoder for the next packet. The CPAL callback kept running but received silence, and the decoder position stopped advancing just after the first packet.
- Fix: report `None` for frame length because packet boundaries are internal to `SymphoniaSource`; its iterator transparently decodes subsequent packets.
- `cargo test --manifest-path src-tauri/Cargo.toml --offline audio_engine::tests::playback_source_advances_when_consumed_through_dynamic_mixer`: passed.
- `cargo test --manifest-path src-tauri/Cargo.toml --offline selected_output_stream_consumes_and_seeks_playback -- --ignored --nocapture`: passed on the available Linux CPAL/PipeWire output. The test verifies callback invocations, decoder position advancement, position-preserving device switching, a decoder seek, and resumed advancement.
- `cargo check --manifest-path src-tauri/Cargo.toml --offline`: passed.
- `npm run lint` and `npm run build`: passed; lint/build retain existing warnings.

### Stage 3
- `cargo fmt --manifest-path src-tauri/Cargo.toml -- src-tauri/src/audio_dsp.rs src-tauri/src/audio_engine.rs src-tauri/src/lib.rs src-tauri/src/plugins/mod.rs`: passed.
- `cargo check --manifest-path src-tauri/Cargo.toml --offline`: passed (pre-existing unused `discord-rich-presence` manifest warning).
- `cargo test --manifest-path src-tauri/Cargo.toml --offline`: passed (48 passed, 0 failed, 8 ignored).
- `audio_dsp::tests`: 6 passed, covering response/stability, flat response, gain changes, stereo state separation, bypass, runtime smoothing, validation, and common sample rates.
- `selected_output_stream_consumes_and_seeks_playback -- --ignored --nocapture`: passed on the available Linux CPAL/PipeWire output with EQ enabled; verifies callback operation, position-aware output switching, seeking, and continued playback.
- `npm run lint`: passed with pre-existing warnings; `npm run build`: passed.

### Stage 3 follow-up
- Startup cause: the Rust audio worker starts with the OS default, while saved output selection was only applied by a Settings-page mount effect. The app can now restore the persisted output preference from the native audio bootstrap, before playback is allowed to start; this does not depend on Settings mounting.
- Output restoration resolves saved identifiers against enumerated devices and their persisted names. Unavailable selections remain saved and are remembered by Rust; playback falls back to a working output, Rust retries reconnection, and the frontend retries name resolution every five seconds until the preference returns.
- A generation check and serialized selection queue prevent a late startup restore from overriding a newer user selection.
- Equalizer presets (Flat, Bass Boost, Deep Bass, Electronic, Hip-Hop, Rock, Metal, Pop, Vocal Clarity, Acoustic, Classical, Jazz, Podcast, Night Listening) apply real values to the existing DSP bands. Preset and custom gains share the existing persisted Zustand settings; manual gain edits switch the profile to Custom. Selecting a preset enables the plugin, reset selects Flat, and the Player continues syncing these settings to Rust.
- Equalizer controls were removed from general Settings and moved into a dedicated modal opened by the Equalizer plugin's Settings button in Marketplace → Plugins.
- `cargo check --manifest-path src-tauri/Cargo.toml --offline`: passed (pre-existing unused `discord-rich-presence` warning).
- `cargo test --manifest-path src-tauri/Cargo.toml --offline`: 48 passed, 0 failed, 8 ignored.
- `selected_output_stream_consumes_and_seeks_playback -- --ignored --nocapture`: passed on the available Linux CPAL/PipeWire output, including an unavailable saved-device fallback followed by device selection, playback advancement, seeking, and continued playback.
- `npm run lint` and `npm run build`: passed; lint/build retain existing warnings.

### Requested Stage 5 — custom/native window title bar
- Kept Tauri's configured `decorations: false` as the default custom Aurora title bar. Added the persisted `titleBarMode` setting (`custom` by default, or `native`) to the existing Zustand `aurora-settings` persistence.
- Used Tauri v2's `Window.setDecorations` API with a serialized request queue. Startup applies the saved mode from `AppShell`; failures roll back to the last successfully applied mode and are reported through the app toast UI.
- The custom title bar is rendered only after custom decorations are active, and is omitted entirely in native mode. Custom drag regions are limited to the left title area; control buttons remain outside the drag region. Double-click toggles maximize, and resize events plus successful control actions keep the maximize/restore state current.
- Added the Tauri `core:window:allow-set-decorations` capability. Tauri v2/Tao implementations expose runtime decoration changes on Windows, Linux, and macOS desktop; macOS native mode uses OS title-bar controls, while custom mode removes them with window decorations disabled.
- `cargo check --manifest-path src-tauri/Cargo.toml --offline`: passed (pre-existing unused `discord-rich-presence` warning).
- `cargo test --manifest-path src-tauri/Cargo.toml --offline`: 48 passed, 0 failed, 8 ignored.
- `npm run lint`: passed with existing warnings; `npm run build`: passed.
- `rustup target list --installed`: only `x86_64-unknown-linux-gnu` is installed.

### Requested Stage 6 — first-launch onboarding (original roadmap Stage 8)
- Added onboarding completion to the existing Zustand `aurora-settings` persistence. First launch opens setup; closing it without finishing leaves completion unset so it opens again after restart. Finish and Skip persist completion; manual reopening uses transient UI state and does not clear or rewrite that marker.
- Added an accessible six-step flow for Welcome, audio output, EQ preset, appearance/theme and title-bar mode, optional library import, and completion. Audio device enumeration/selection, EQ presets, theme/title-bar state, and folder/file import reuse their existing implementations. Folder import is a one-time import; the application does not watch the selected directory.
- Added a Settings entry to reopen setup. Current preferences are read directly from the shared stores; choices apply immediately and remain in effect when navigating between steps. Failed audio output changes show the native error without replacing the saved preference; title-bar failures continue to use the existing rollback and toast handling.
- Modified files: `package.json`, `src/store/useSettingsStore.ts`, `src/components/AppShell.tsx`, `src/pages/SettingsPage.tsx`; added `src/components/OnboardingModal.tsx`, `src/lib/onboardingState.js`, and `tests/onboardingState.test.mjs`.
- Verification: `npm test` passed (3 onboarding state/hydration tests); `npm run lint` passed with pre-existing warnings; `npm run build` passed. `cargo check --manifest-path src-tauri/Cargo.toml --offline` passed and `cargo test --manifest-path src-tauri/Cargo.toml --offline` passed (48 passed, 8 ignored); no Rust code was changed for this task.
- Manual desktop GUI verification was not performed. Audio hardware selection, actual Tauri window-decoration changes, keyboard/focus behavior, and visual layout require a running desktop session. Windows/macOS runtime compatibility was not tested. No background directory watching is implemented.

### Requested Stage 7 — Full Mode audio visualization (original roadmap Stage 9)
- Added a three-band bass/mid/treble + RMS analyzer to `PlaybackSource`, after equalizer processing and output volume scaling. The analyzer uses lightweight one-pole splits, 512-frame RMS blocks, envelope smoothing, and atomic snapshots; it adds no allocations or locks to the audio callback.
- Exposed the snapshot in the existing `audio_get_state` response, so native playback reuses its 200 ms poll with no additional visualization IPC. An enable command and persisted `visualizationEnabled` setting (default on) allow the analyzer to stop processing when disabled; visualization synchronization failures do not block playback initialization.
- Full Mode draws theme-accented, audio-reactive contour waves around the artwork and waves around playback controls on a canvas. The contour waves use stronger level sensitivity, opacity, and spacing to remain visible around the full artwork outline. A single `requestAnimationFrame` loop runs only while Full Mode is open, playback is active, and the setting is enabled; it uses resize observation and caps device-pixel ratio at 2. Missing artwork uses the existing placeholder, which remains the visual target.
- The existing HTML-audio fallback is analyzed through `captureStream` when supported; the captured stream feeds an analyser and zero-gain output branch while original playback remains unchanged. Unsupported browser audio capture reports an unavailable-visualization toast without affecting playback. Rust analysis is shared across native output devices because it taps the common decoded/DSP source.
- Modified files: `src-tauri/src/audio_analysis.rs`, `src-tauri/src/audio_engine.rs`, `src-tauri/src/lib.rs`, `src/lib/nativeAudio.ts`, `src/store/useSettingsStore.ts`, `src/components/Player.tsx`, `src/pages/SettingsPage.tsx`, `src/components/NowPlayingScreen.tsx`; added `src/components/FullModeVisualizer.tsx`.
- Verification: Rust check passed; Rust tests passed (50 passed, 8 ignored), including distinct low/high-frequency response, disable/clear behavior, and analysis through the playback source/mixer. Frontend lint and production build passed with existing warnings; the existing 3 onboarding state tests also pass.
- No physical listening or desktop GUI test was possible here. Automated signal tests verify actual synthetic samples through the analysis and playback-source path, not acoustic output or the rendered desktop visuals. `captureStream` fallback support is feature-detected; browser audio sources on WebViews without capture support have no visualization, while audio continues normally.

### Requested Stage 8 — lyrics script detection and romanization (original roadmap Stage 6)
- Added contextual Unicode script composition for Latin, Cyrillic, Hiragana, Katakana, Han, and Hangul. Kanji plus Kana identifies Japanese; Han-only lyrics use language metadata or `franc-min` context and ambiguous/short text is withheld instead of guessed. Cyrillic romanization uses language metadata, distinctive characters, or language detection and never defaults uncertain text to Russian.
- Added lazy, offline romanization: dictionary-derived Japanese readings converted to Hepburn, Chinese Hanyu Pinyin with tone marks, Korean Revised Romanization with pronunciation rules, and language-specific Cyrillic transliteration for supported languages. Unreadable Kanji remain unchanged and produce an explicit notice.
- LyricsView offers Original/Romanized controls only when detection finds a supported script. It romanizes parsed line text while retaining original line IDs, timestamps, word timings, seeking, and active-line tracking. Romanized display uses line-level highlighting where original word-level timing cannot map to new text. Romanized lines are cached in memory by source text and script; switching tracks/candidates cannot reuse a stale display. LRCLIB and fallback provider responses remain unchanged.
- Verification: `npm test` passed (13 tests, including Russian/Ukrainian, Japanese Kana/Kanji, Chinese, Korean, mixed scripts, ambiguity, unknown Kanji, preserved synchronization, and track/source cache keys); `npm run lint` passed with pre-existing warnings; `npm run build` passed and emitted the local ~4.8 MB Kuromojin dictionary. `cargo check --manifest-path src-tauri/Cargo.toml --offline` passed; no Rust code was changed.
- Automated romanization examples passed; lyric quality and the LyricsView controls were not manually reviewed in a running desktop session. Language detection intentionally declines short/ambiguous Cyrillic and Han-only lyrics. The bundled dictionary may not know every proper name or Kanji reading; unsupported Kanji stay in the original script. Japanese long vowels are represented with repeated vowels by the Hepburn converter (for example `oo`), not macrons.

### Requested Stage 8.1 — Romanized lyrics sync and persistent display preference
- Estimated word timings now use the displayed text. Romanized lyrics render the same word/character progress treatment as Original mode, with each estimated span constrained to its unchanged lyric-line interval; Original mode retains its existing source timings. Japanese Romanization exposes Kuromoji token boundaries as word separators so highlighting follows readable romanized words instead of treating a full line as one word.
- Added one global `lyricsDisplayMode` (`original` by default, or `romanized`) to the existing `aurora-settings` Zustand persistence. Lyrics controls, Settings, and a new onboarding step read/write that same preference. Romanization starts automatically for supported lyrics; while it is being detected/converted, the preferred Romanized view avoids flashing Original lyrics. Unsupported/ambiguous text and conversion failures fall back to Original without changing the saved preference.
- Added `src/lib/lyricsSync.js` for representation-based estimates and `src/lib/lyricsDisplayPreference.js` for safe persisted-mode normalization. Updated `src/components/LyricsView.tsx`, `src/store/useSettingsStore.ts`, `src/pages/SettingsPage.tsx`, `src/components/OnboardingModal.tsx`, and the romanization/sync/preference tests.
- Verification: `npm test` passed (21 tests), including Japanese Kanji-derived readings, Cyrillic, Korean, Chinese, preserved line intervals/source timings, punctuation and varied lengths, and Zustand persistence rehydration for both modes. `npm run lint` passed with existing warnings; `npm run build` passed with the existing large-chunk and ineffective-dynamic-import notices. No Rust files were changed, so Rust checks were not required.
- Automated tests and production compilation passed. Actual GUI playback/switching and application restart were not manually tested in a desktop session.

## Known Issues and Unresolved Problems

- **Windows build & runtime not directly tested on this Linux host**: `x86_64-pc-windows-gnu` / `x86_64-pc-windows-msvc` Rust std targets are not installed locally and sandbox network access is disabled, so Windows compilation and live WASAPI playback/device behavior could not be executed in this environment.
- **Linux runtime GUI/audio hardware playback**: Unit tests verify `SymphoniaSource`, `PlaybackSource`, and path normalization, while interactive desktop GUI playback was not launched in a windowed session here.
- **Physical speaker output was not acoustically verified**: the regression test exercised an active CPAL output callback via the available Linux PipeWire device and verified non-silent test content was consumed through the mixer by decoder position advancement, but this environment does not establish that physical speakers produced audible sound.
- **EQ listening validation**: coefficient and signal-processing behavior is unit-tested, and the enabled EQ path is exercised through CPAL in the host integration test; subjective listening and Windows/WASAPI playback remain unverified.
- **Startup preference restart validation**: the bootstrap, preference resolution, playback gate, and host CPAL fallback path are covered by implementation and checks, but a full GUI close/relaunch and hot-plug cycle could not be exercised in this session.
- **Title-bar runtime validation**: frontend/Rust compilation and Tauri capability validation passed, but drag, native controls, maximize/restore, runtime mode switching, and restart persistence were not manually exercised in a desktop GUI. Windows and macOS targets are not installed; cross-platform runtime behavior remains unverified here.
- **Onboarding runtime validation**: persisted state transitions are unit-tested, but the onboarding flow has not been manually exercised in a Tauri desktop session. Audio device selection and native title-bar changes depend on the existing desktop integrations and still require GUI/hardware verification.
- **Visualization runtime validation**: frequency response and post-DSP playback-path analysis are covered by Rust tests, but actual music, animation appearance, and pause/stop behavior were not manually verified in a desktop GUI. Browser-fallback visualization depends on `HTMLMediaElement.captureStream`/`webkitCaptureStream`; unsupported WebViews show a toast and continue playback without the effect.
- **Lyrics romanization coverage**: the LRCLIB and fallback responses currently contain no structured language field; `[la:]` lyrics tags and optional track metadata are used when present, otherwise contextual detection is used. Short/ambiguous scripts are not romanized rather than guessed. The local Japanese dictionary has finite vocabulary, so unknown Kanji and some ambiguous/polyphonic readings may remain unchanged or require user review.
- **macOS fullscreen decoration changes**: the underlying Tao implementation defers decoration-mask changes until the window exits fullscreen. The selected mode is retained, and the OS/custom title bar reflects it after fullscreen exits.
- **Pre-existing formatting/lint warnings**: `cargo fmt --check` across the entire repo reports pre-existing formatting differences in untouched files (`src-tauri/src/commands/misc.rs`, `desktop.rs`, `discord/mod.rs`, `main.rs`), and `oxlint` reports existing warnings.

## Important Decisions Future Stages Must Respect

- Keep `AudioEngineState` and Tauri command signatures (`audio_play`, `audio_pause`, `audio_resume`, `audio_stop`, `audio_seek`, `audio_set_volume`, `audio_get_state`) backwards-compatible while extending `AudioPlaybackState` additively (`error: Option<String>`).
- Keep the `cpal` (`AudioOutput`) + `dynamic_mixer` + `SymphoniaSource` + `PlaybackSource` architecture modular. Explicit device selection/recreation, the 10-band biquad DSP processor, and the lock-free post-DSP visualization tap are implemented.
- Keep EQ parameters in the lock-free shared atomic settings block; preserve `PlaybackSource` as the sole decoded audio/DSP path so all device switches and recoveries retain equalization.
- Preserve `AURORA_OVERHAUL_PROGRESS.md` as the authoritative cross-session progress record.

## Requested Stage 9 — Final release implementation and polish

### Implemented

- Added a global, temporary Zustand download selection keyed by YouTube video ID. Selection order survives new searches/results, duplicates are rejected, and removing/re-adding places an item at the end. Search-result checkboxes are hidden until hover/focus, then visible globally after the first selection.
- Added a compact queue summary above the fixed player with ordered review/removal, clear-all, current item, completed/failed/pending counts, cancellation of pending work, and retry of failures. Queue execution is sequential through the existing `download_track` Tauri command. Each successful track is inserted into the frontend library only after its download completes; the backend also upserts tracks in the same request order. Per-song failures continue the queue without reordering successes. The queue is intentionally not persisted; on shutdown, the active yt-dlp child is killed on drop and completed library entries remain.
- Fixed failed-download retry corruption: incomplete MP3s are removed after errors and are no longer treated as valid cache entries without readable duration metadata.
- Added an explicit Settings action to install/update the official yt-dlp standalone release in Aurora's app data directory. It does not silently download binaries; downloaded files are size-checked and executed for a version check before replacing the installed file. Windows uses `yt-dlp.exe`; executable and argument paths now use `OsString` so spaces and Unicode are not lossy-converted. Windows replacement retains/restores the previous binary if installation fails. PATH, configured paths, bundled binaries, and Python-module discovery remain supported. FFmpeg remains a separate requirement and is searched by yt-dlp on PATH, with `AURORA_FFMPEG_PATH` supported.
- Added an opt-in, persisted track volume-normalization setting. A background decoder pass estimates RMS gain, caches it for the process lifetime, smooths gain changes, preserves master volume, and applies a sample-peak limiter while enabled. Analysis failure logs a warning and playback continues at unity gain. This is RMS normalization, not EBU R128/ReplayGain; existing ReplayGain tags are not read.
- Added a Track Details audio-quality inspector for managed local files. It reports detected codec, container, bitrate/sample rate/bit depth/channels when available, duration, size, lossless-codec classification, and track source metadata. It explicitly warns that codec/bitrate cannot prove source quality; it does not claim to detect fake lossless files.
- Removed the static, permanently disabled Listen Along row from Track Details rather than presenting a nonfunctional control.

### Files changed for Stage 9

- Frontend: `src/lib/downloadQueue.js`, `src/store/useDownloadQueueStore.ts`, `src/components/DownloadQueueBar.tsx`, `src/components/AppShell.tsx`, `src/components/TrackList.tsx`, `src/lib/api.ts`, `src/lib/nativeAudio.ts`, `src/store/useSettingsStore.ts`, `src/components/Player.tsx`, `src/pages/SettingsPage.tsx`, and `src/pages/TrackPage.tsx`.
- Rust: `src-tauri/src/audio_normalization.rs`, `src-tauri/src/audio_engine.rs`, `src-tauri/src/media/metadata.rs`, `src-tauri/src/media/ytdlp.rs`, `src-tauri/src/commands/media.rs`, `src-tauri/src/commands/misc.rs`, and `src-tauri/src/lib.rs`.
- Tests: `tests/downloadQueue.test.mjs`, plus focused Rust tests in `audio_normalization.rs`, `media/metadata.rs`, and `media/ytdlp.rs`.

### Verification

- Frontend automated tests: `npm test` passed, 25 tests.
- Frontend lint: `npm run lint` completed with the repository's existing warnings (unused items, hook warnings, and formatting-related warnings); no lint errors were emitted.
- Frontend production build: `npm run build` passed. Existing large-chunk and ineffective dynamic-import notices remain.
- Rust: `cargo check --manifest-path src-tauri/Cargo.toml` passed; `cargo test --manifest-path src-tauri/Cargo.toml` passed (57 passed, 8 ignored). The ignored tests include live YouTube download/search, device-dependent audio, and external services. One pre-existing unused-dependency warning for `discord-rich-presence` remains.
- Local tool check: `yt-dlp --version` reported `2026.11.23`; `ffmpeg -version` reported `n9.1`. The `live_ytdlp_status` test passed against the installed PATH binary. No external download or standalone-installer run was performed.
- These are automated tests/builds and local binary checks only. The Linux desktop GUI, physical audio, YouTube downloads, the new queue UI, and normalization listening behavior were not manually exercised.

### Release blockers, limitations, and required manual verification

- **Gapless playback was not implemented.** The current engine has one active decoder/source and reports end-of-track through a worker poll; the frontend starts the next source afterward. There is no native preloaded-track handoff or frontend state-adoption protocol. A safe implementation must handle decoder sample-rate/channel changes, seeking, pause/resume, device recovery, and track identity without racing the DSP callback. Adding a simple overlap or changing the `ended` flag would not provide reliable gapless playback and risks corrupting playback state. Treat gapless playback as a release blocker if it is required.
- **Historical Stage 4 per-device audio profiles remain outstanding** per the original roadmap. Device selection and global EQ remain available, but EQ profiles are not stored separately per output device.
- **Queue progress is item-level**, not byte/percentage-level; yt-dlp output remains collected until the command exits. Cancel stops pending queue work but lets the active download finish. The queue selection is ephemeral and cannot resume after application shutdown.
- **Normalization limitations:** RMS is an approximation, not perceptual loudness. No ReplayGain metadata is consumed; sample-peak limiting does not provide true-peak guarantees. Different equalizer settings can affect perceived loudness. Validate with varied real tracks and EQ settings before enabling by default; it is off by default.
- **Inspector limitations:** container identification uses the file extension, and source metadata comes from the library track record. Lossless classification describes the decoded codec only. No spectral provenance analysis is performed.
- **Windows/macOS:** only `x86_64-unknown-linux-gnu` is installed. No Windows/macOS compile, runtime, Tauri packaging, WASAPI/CoreAudio, or standalone yt-dlp installer execution was possible. The Unicode/spaces process test passed on Linux using OS-native argument handling, but Windows process behavior remains unverified.
- **Required release checks:** manually exercise multi-search selection and exact queue/library order, retries after a real failed download, cancel-pending and app shutdown; verify Windows standalone install/update, FFmpeg discovery, Unicode/spaced paths, and cancellation; test Linux/Windows/macOS audio switching, normalization with EQ, inspector display, title bars, onboarding, lyrics, and visualizer in packaged GUI builds. Gapless and per-device profiles require a scope decision or implementation before claiming those roadmap items complete.
