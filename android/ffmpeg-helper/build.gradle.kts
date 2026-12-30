// Optional same-key-signed companion helper APK.
//
// The base AuroraMP APK deliberately ships neither yt-dlp nor ffmpeg. Android
// 10+ (including Android 17) forbids executing native binaries from writable
// app storage, so if full ffmpeg CLI/libav transcoding is ever required, build
// ffmpeg as native `.so` libraries with the Android NDK, place them in
// `src/main/jniLibs/arm64-v8a/`, and build this module with the same signing
// key as `:app`. Android then installs those libraries into the helper's
// protected `nativeLibraryDir`. See README.md in this directory.
plugins {
    id("com.android.application")
}

android {
    namespace = "app.auroramp.mobile.ffmpeghelper"
    compileSdk = 37
    ndkVersion = "29.0.14206865"

    defaultConfig {
        applicationId = "app.auroramp.mobile.ffmpeg"
        minSdk = 26
        targetSdk = 37
        versionCode = 1700
        versionName = "1.7.0"
        ndk {
            abiFilters += listOf("arm64-v8a")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    sourceSets {
        getByName("main") {
            jniLibs.srcDirs("src/main/jniLibs")
        }
    }
}
