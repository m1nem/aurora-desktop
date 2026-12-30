import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("com.chaquo.python")
}

android {
    namespace = "app.auroramp.mobile"
    compileSdk = 37
    ndkVersion = "29.0.14206865"

    defaultConfig {
        applicationId = "app.auroramp.mobile"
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

    buildTypes {
        debug {
            isMinifyEnabled = false
        }
        release {
            isMinifyEnabled = false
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
        version = "3.14"
        pyc {
            src = false
        }
    }
}
