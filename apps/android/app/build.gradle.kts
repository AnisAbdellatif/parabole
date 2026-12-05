plugins {
    id("com.android.application")
}

val repoRoot = rootProject.projectDir.parentFile.parentFile
val uniffiOutDir = layout.buildDirectory.dir("generated/uniffi")
val jniLibsOutDir = layout.projectDirectory.dir("src/main/jniLibs")

val buildRustJniLibs = tasks.register<Exec>("buildRustJniLibs") {
    group = "rust"
    description = "Cross-compile parabole-ffi for Android ABIs"
    workingDir = repoRoot
    commandLine("bash", "scripts/build-android-ffi.sh")
    inputs.dir(repoRoot.resolve("crates/ffi/src"))
    inputs.file(repoRoot.resolve("crates/ffi/Cargo.toml"))
    inputs.file(repoRoot.resolve("scripts/build-android-ffi.sh"))
    outputs.dir(repoRoot.resolve("target/android-jniLibs"))
}

val syncRustJniLibs = tasks.register<Sync>("syncRustJniLibs") {
    group = "rust"
    description = "Copy Rust .so files into app/src/main/jniLibs"
    dependsOn(buildRustJniLibs)
    from(repoRoot.resolve("target/android-jniLibs"))
    into(jniLibsOutDir)
}

val syncUniffiBindings = tasks.register<Exec>("syncUniffiBindings") {
    group = "rust"
    description = "Generate UniFFI Kotlin bindings into app/build/generated/uniffi"
    workingDir = repoRoot
    val outPath = uniffiOutDir.get().asFile.absolutePath
    commandLine(
        "bash",
        "-c",
        """
        set -euo pipefail
        bash scripts/gen-bindings.sh
        tdir="$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys;print(json.load(sys.stdin)["target_directory"])')"
        mkdir -p "$outPath/uniffi/parabole_ffi"
        cp "${'$'}tdir/uniffi/kotlin/uniffi/parabole_ffi/parabole_ffi.kt" "$outPath/uniffi/parabole_ffi/parabole_ffi.kt"
        """.trimIndent(),
    )
    inputs.dir(repoRoot.resolve("crates/ffi/src"))
    inputs.file(repoRoot.resolve("crates/ffi/Cargo.toml"))
    inputs.file(repoRoot.resolve("scripts/gen-bindings.sh"))
    outputs.dir(uniffiOutDir)
}

android {
    namespace = "app.parabole.spike"
    compileSdk {
        version = release(37) {
            minorApiLevel = 1
        }
    }

    defaultConfig {
        applicationId = "app.parabole.spike"
        minSdk = 23
        targetSdk = 37
        versionCode = 1
        versionName = "0.1.0"
    }

    buildTypes {
        release {
            isMinifyEnabled = false
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    sourceSets {
        getByName("main") {
            kotlin.directories.add(uniffiOutDir.get().asFile.absolutePath)
        }
    }
}

tasks.matching { it.name == "preBuild" }.configureEach {
    dependsOn(syncRustJniLibs, syncUniffiBindings)
}

dependencies {
    val media3Version = "1.11.1"
    implementation("androidx.media3:media3-exoplayer:$media3Version")
    implementation("androidx.media3:media3-exoplayer-hls:$media3Version")
    implementation("androidx.media3:media3-ui:$media3Version")
    implementation("net.java.dev.jna:jna:5.19.1@aar")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.11.0")
}
