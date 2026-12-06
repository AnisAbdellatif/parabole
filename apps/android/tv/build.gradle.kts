plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

// Lean builds: -PengineMpv=false -PengineVlc=false -PengineFfmpeg=false leave that engine (and its native libs) out of the APK.
fun engineOn(name: String) = providers.gradleProperty(name).map { it != "false" }.getOrElse(true)
val engineMpv = engineOn("engineMpv")
val engineVlc = engineOn("engineVlc")
// The FFmpeg decoder AAR is built locally by scripts/build-media3-ffmpeg.sh and is not committed.
val ffmpegAar = rootProject.file(".local/media3-ffmpeg/media3-ffmpeg-decoder-1.11.1.aar")
val engineFfmpeg = engineOn("engineFfmpeg") && ffmpegAar.exists().also { found ->
    if (!found && engineOn("engineFfmpeg")) logger.warn("FFmpeg audio decoder AAR missing; run scripts/build-media3-ffmpeg.sh. Building without it.")
}

android {
    namespace = "app.parabole.tv"
    compileSdk {
        version = release(37) {
            minorApiLevel = 1
        }
    }

    defaultConfig {
        applicationId = "app.parabole.tv"
        minSdk = 23
        targetSdk = 37
        versionCode = 1
        versionName = "0.1.0"
        buildConfigField("boolean", "ENGINE_MPV", "$engineMpv")
        buildConfigField("boolean", "ENGINE_VLC", "$engineVlc")
        buildConfigField("boolean", "ENGINE_FFMPEG", "$engineFfmpeg")
    }

    buildFeatures {
        buildConfig = true
    }

    packaging {
        jniLibs {
            useLegacyPackaging = false
            // libmpv and libVLC each ship their own libc++_shared.so; one copy serves both (checked on device).
            pickFirsts += "**/libc++_shared.so"
        }
    }

    splits {
        abi {
            isEnable = true
            reset()
            include("arm64-v8a", "armeabi-v7a", "x86_64")
            isUniversalApk = true
        }
    }

    // R8 is off by default. `-Pminify` turns it on for debug and release alike, to exercise the keep rules on a device.
    val minify = providers.gradleProperty("minify").isPresent
    buildTypes {
        debug {
            isMinifyEnabled = minify
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
        }
        release {
            isMinifyEnabled = minify
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    lint {
        abortOnError = true
    }
}

dependencies {
    implementation(project(":shared"))
    implementation(project(":player-exo"))
    if (engineMpv) runtimeOnly(project(":player-mpv"))
    if (engineVlc) runtimeOnly(project(":player-vlc"))
    if (engineFfmpeg) runtimeOnly(files(ffmpegAar))
    implementation(platform("androidx.compose:compose-bom:2025.09.01"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.tv:tv-material:1.1.0")
    implementation("androidx.activity:activity-compose:1.13.0")
    implementation("androidx.media3:media3-ui:1.11.1")
    implementation("io.coil-kt.coil3:coil-compose:3.6.3")
    implementation("io.coil-kt.coil3:coil-network-okhttp:3.6.3")
}
