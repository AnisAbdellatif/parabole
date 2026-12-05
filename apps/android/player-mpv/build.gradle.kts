plugins {
    id("com.android.library")
}

android {
    namespace = "app.parabole.player.mpv"
    compileSdk {
        version = release(37) {
            minorApiLevel = 1
        }
    }
    defaultConfig {
        minSdk = 23
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

dependencies {
    implementation(project(":shared"))
    // GPL-3.0-or-later binaries (mpv + FFmpeg built GPL), MIT wrapper sources. ABIs: arm64-v8a, armeabi-v7a, x86, x86_64.
    implementation("dev.jdtech.mpv:libmpv:1.1.0")
}
