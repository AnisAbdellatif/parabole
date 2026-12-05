plugins {
    id("com.android.library")
}

android {
    namespace = "app.parabole.player.vlc"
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
    // LGPL-2.1. Native size is large (libvlc.so is 38-52 MB per ABI before compression); ABI splits keep one ABI per APK.
    implementation("org.videolan.android:libvlc-all:3.7.8")
}
