import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("com.chaquo.python")
}

// Debug/local builds default to arm64-v8a. Release CI passes -PauroraAbi=...
// to produce clean per-ABI APKs for arm64-v8a and armeabi-v7a without changing
// the normal local debug workflow.
val requestedAbi = providers.gradleProperty("auroraAbi")
    .map { it.trim() }
    .filter { it.isNotEmpty() }
    .orElse("arm64-v8a")
    .get()
require(requestedAbi == "arm64-v8a" || requestedAbi == "armeabi-v7a") {
    "Unsupported auroraAbi '$requestedAbi' (expected arm64-v8a or armeabi-v7a)"
}

// Release signing comes from CI secrets when configured. When absent, release
// builds fall back explicitly to the debug signing key so CI still produces an
// installable APK; the workflow prints a warning about uninstall/upgrade
// implications when switching to a future release-signed build.
val releaseStorePath = System.getenv("AURORA_ANDROID_KEYSTORE")?.trim().orEmpty()
val releaseStorePassword = System.getenv("AURORA_ANDROID_KEYSTORE_PASSWORD").orEmpty()
val releaseKeyAlias = System.getenv("AURORA_ANDROID_KEY_ALIAS")?.trim().orEmpty()
val releaseKeyPassword = System.getenv("AURORA_ANDROID_KEY_PASSWORD").orEmpty()
val hasReleaseSigning = releaseStorePath.isNotEmpty() &&
    releaseStorePassword.isNotEmpty() &&
    releaseKeyAlias.isNotEmpty() &&
    releaseKeyPassword.isNotEmpty()

android {
    namespace = "app.auroramp.mobile"
    compileSdk = 37
    ndkVersion = "29.0.14206865"

    defaultConfig {
        applicationId = "app.auroramp.mobile"
        minSdk = 26
        targetSdk = 37
        versionCode = 1800
        versionName = "1.8.0"
        ndk {
            abiFilters += listOf(requestedAbi)
        }
    }

    signingConfigs {
        if (hasReleaseSigning) {
            create("release") {
                storeFile = file(releaseStorePath)
                storePassword = releaseStorePassword
                keyAlias = releaseKeyAlias
                keyPassword = releaseKeyPassword
            }
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildTypes {
        debug {
            isMinifyEnabled = false
        }
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.getByName(if (hasReleaseSigning) "release" else "debug")
        }
    }

    packaging {
        jniLibs {
            useLegacyPackaging = false
        }
    }

    sourceSets {
        getByName("main") {
            jniLibs.srcDirs("src/main/jniLibs")
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_17)
    }
}

// Chaquopy embeds only the Python runtime and the tiny aurora_bridge module.
// No pip requirements: yt-dlp is deliberately NOT packaged in the base APK.
chaquopy {
    defaultConfig {
        version = "3.11"
        pyc {
            src = false
        }
    }
}
