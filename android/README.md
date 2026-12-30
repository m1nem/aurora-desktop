# AuroraMP Android

AuroraMP's Android port keeps the app in Rust + `iced` (wgpu) and wraps it in a
thin Kotlin `NativeActivity` + Gradle shell. The desktop build is unchanged.

## Architecture

- `src/android.rs` / `src/android_bridge.rs`: `android-activity` entry point and JNI bridge to Kotlin.
- `android/vendor/iced_winit`: minimal patched `iced_winit 0.14.1` that gives winit the `AndroidApp`, defers window creation until the native surface exists, and recreates the wgpu surface after background/resume.
- `android/app`: Kotlin shell:
  - `MainActivity`: edge-to-edge window, WindowInsets (status/nav/cutout/IME) reporting into iced.
  - `Bridge`: JNI methods for MediaStore audio import (`READ_MEDIA_AUDIO` runtime permission), embedded Python execution, media metadata/playback updates, and the optional companion APK installer.
  - `PlaybackService`: `mediaPlayback` foreground service, platform `MediaSession`, MediaStyle notification controls, AudioFocus, partial wake lock.
  - `aurora_bridge.py`: tiny Chaquopy bridge that imports the verified, read-only `yt-dlp.zip` from app-private storage. **No pip requirements and no yt-dlp in the base APK.**
- `src/ui/mobile.rs`: mobile-first iced layout — bottom navigation (Library / Search / Playlists / Settings), one-tap Marketplace header button, Marketplace Themes/Plugins, mini-player, full-screen Now Playing, touch targets, safe-area insets, and the yt-dlp dependency panel inside Marketplace → Plugins → yt-dlp.
- `android/ffmpeg-helper`: optional same-key-signed companion helper APK scaffold (no ffmpeg binaries included).

## Dependencies model (Android 17)

- yt-dlp is pure Python: **Marketplace → Plugins → yt-dlp → Install dependencies** downloads the official `yt-dlp` zipapp plus `SHA2-256SUMS` over HTTPS, verifies SHA-256, writes it atomically to `files/aurora-data/plugins/yt-dlp/yt-dlp.zip` with read-only permissions (`0444`, directory `0555`), and runs it inside the embedded Chaquopy Python 3.11 interpreter (Chaquopy Python 3.11 is the newest runtime that supports both arm64-v8a and armeabi-v7a; Python 3.12+ drops 32-bit ABIs) (never `execve()` from writable storage). An update/remove flow is included.
- YouTube's current JS challenge checks may require a JS runtime (Deno/QuickJS). The app embeds only Python and surfaces this limitation in the UI.
- ffmpeg is not bundled: downloads request native-playable M4A/MP3 via yt-dlp with no ffmpeg postprocessor, and playback uses pure-Rust `rodio`/`symphonia` with Oboe/AAudio output. Full ffmpeg transcoding, if ever needed, is supported via the optional companion APK installed through `PackageInstaller`.

## Build

Requires Rust with `aarch64-linux-android` (and `armv7-linux-androideabi` for 32-bit release builds), `cargo-ndk 4.1.2`, JDK 21 (Java 17 bytecode target), Android SDK platform `android-37.0` + build-tools `37.0.0`, and NDK `29.0.14206865`.

```bash
export ANDROID_HOME="$HOME/Android/Sdk"
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/29.0.14206865"

# Build the Rust cdylib into jniLibs (link libc++_shared for Oboe/C++ symbols)
cargo ndk -t arm64-v8a -P 26 --link-libcxx-shared \
  -o android/app/src/main/jniLibs build --release --lib

# Build debug APK (Gradle 9.9.4 / AGP 9.5.3)
cd android
./gradlew :app:assembleDebug
```

The debug APK is written to `android/app/build/outputs/apk/debug/app-debug.apk` and defaults to `arm64-v8a`.

### Release builds (arm64-v8a + armeabi-v7a)

The release workflow builds both ABIs and publishes per-ABI APKs named
`AuroraMP-<version>-android-arm64-v8a.apk` and
`AuroraMP-<version>-android-armeabi-v7a.apk`. Locally:

```bash
for abi in arm64-v8a armeabi-v7a; do
  cargo ndk -t "$abi" -P 26 --link-libcxx-shared \
    -o android/app/src/main/jniLibs build --release --lib
done
cd android
./gradlew :app:assembleRelease -PauroraAbi=arm64-v8a
cp app/build/outputs/apk/release/app-release.apk ../dist/AuroraMP-1.8.0-android-arm64-v8a.apk
./gradlew clean :app:assembleRelease -PauroraAbi=armeabi-v7a
cp app/build/outputs/apk/release/app-release.apk ../dist/AuroraMP-1.8.0-android-armeabi-v7a.apk
```

Release signing reads optional environment variables populated from GitHub
Actions secrets: `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`,
`ANDROID_KEY_ALIAS`, and `ANDROID_KEY_PASSWORD`. All four must be set together;
if none are set the workflow emits an explicit warning and falls back to the
debug signing key so CI still produces an installable APK. Debug-signed and
release-signed builds are not upgrade-compatible — uninstall before switching
signing keys.
