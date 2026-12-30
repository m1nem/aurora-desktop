# AuroraMP FFmpeg Helper (optional scaffold)

The base AuroraMP Android APK intentionally does **not** bundle `ffmpeg`, and
it never `execve()`s native binaries from writable app storage. Android 10+
(including Android 17) enforces SELinux/W^X restrictions that make that flow
fail.

For normal playback and YouTube downloads this is not needed:

- yt-dlp on Android requests native-playable M4A/MP3 audio directly
  (`--format bestaudio[ext=m4a]/bestaudio[ext=mp3]/bestaudio`) with no ffmpeg
  postprocessor.
- Playback decodes with pure-Rust `rodio`/`symphonia` and outputs through
  Oboe/AAudio (`cpal`).

## If full ffmpeg transcoding is strictly required

1. Cross-compile ffmpeg as shared libraries (`libavcodec.so`, `libavformat.so`,
   `libavutil.so`, `libswresample.so`, `libffmpegkit`/JNI wrapper, etc.) with
   the Android NDK for `arm64-v8a`.
2. Place the `.so` files in `android/ffmpeg-helper/src/main/jniLibs/arm64-v8a/`.
3. Build with the same signing key as the app (`assembleDebug` uses the shared
   debug keystore; release should reuse the app's release keystore):
   `./gradlew :ffmpeg-helper:assembleDebug`.
4. Copy the resulting `ffmpeg-helper-debug.apk` to the app's private storage:
   `files/aurora-data/companion/auroramp-ffmpeg-helper.apk`.
5. In AuroraMP, open **Marketplace → Plugins → yt-dlp → Install dependencies → Install optional
   FFmpeg helper APK**. Android's `PackageInstaller` installs the helper APK,
   which places native libraries in its protected `nativeLibraryDir` where
   SELinux allows loading them.

This repository intentionally contains no ffmpeg binaries or prebuilt blobs.
