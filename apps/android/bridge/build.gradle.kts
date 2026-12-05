plugins {
    id("com.android.library")
}

val repoRoot = rootProject.projectDir.parentFile.parentFile
val hostScript = repoRoot.resolve("scripts/android-host-lib.sh")
val uniffiKotlinDir = layout.buildDirectory.dir("generated/uniffi/kotlin")
val rustJniLibsDir = repoRoot.resolve("target/android-jniLibs")
val bundledJniLibsDir = layout.buildDirectory.dir("generated/jniLibs")
val skipRust = providers.gradleProperty("skipRust").isPresent
val rustInputs = listOf("crates/ffi/src", "crates/core/src").map { repoRoot.resolve(it) }
val rustFiles = listOf("Cargo.toml", "Cargo.lock", "crates/ffi/Cargo.toml", "crates/core/Cargo.toml").map { repoRoot.resolve(it) }

val buildRustHost = tasks.register<Exec>("buildRustHost") {
    group = "rust"
    description = "Build the host libparabole_ffi used by JVM unit tests"
    workingDir = repoRoot
    commandLine("bash", hostScript.absolutePath, "build")
    onlyIf { !skipRust }
    rustInputs.forEach { inputs.dir(it) }
    inputs.files(rustFiles)
}

val generateUniffiKotlin = tasks.register<Exec>("generateUniffiKotlin") {
    group = "rust"
    description = "Generate the UniFFI Kotlin bindings (never committed)"
    workingDir = repoRoot
    val out = uniffiKotlinDir.get().asFile
    commandLine("bash", hostScript.absolutePath, "kotlin", out.absolutePath)
    onlyIf { !skipRust || !out.exists() }
    rustInputs.forEach { inputs.dir(it) }
    inputs.files(rustFiles)
    inputs.file(repoRoot.resolve("scripts/gen-bindings.sh"))
    inputs.file(hostScript)
    outputs.dir(out)
}

val buildRustAndroid = tasks.register<Exec>("buildRustAndroid") {
    group = "rust"
    description = "Cross-compile parabole-ffi for the Android ABIs (skip with -PskipRust)"
    workingDir = repoRoot
    commandLine("bash", "scripts/build-android-ffi.sh")
    onlyIf { !skipRust }
    rustInputs.forEach { inputs.dir(it) }
    inputs.files(rustFiles)
    inputs.file(repoRoot.resolve("scripts/build-android-ffi.sh"))
    outputs.dir(rustJniLibsDir)
}

val syncJniLibs = tasks.register<Sync>("syncJniLibs") {
    dependsOn(buildRustAndroid)
    from(rustJniLibsDir)
    include("*/libparabole_ffi.so")
    into(bundledJniLibsDir)
}

android {
    namespace = "app.parabole.bridge"
    compileSdk {
        version = release(37) {
            minorApiLevel = 1
        }
    }
    defaultConfig {
        minSdk = 23
        consumerProguardFiles("consumer-rules.pro")
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    sourceSets {
        getByName("main") {
            kotlin.directories.add(uniffiKotlinDir.get().asFile.absolutePath)
            jniLibs.directories.add(bundledJniLibsDir.get().asFile.absolutePath)
        }
    }
}

tasks.matching { it.name == "preBuild" }.configureEach { dependsOn(generateUniffiKotlin) }
tasks.matching { it.name.matches(Regex("merge.*JniLibFolders")) }.configureEach { dependsOn(syncJniLibs) }

dependencies {
    api("net.java.dev.jna:jna:5.19.1@aar")
    api("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.11.0")
}
