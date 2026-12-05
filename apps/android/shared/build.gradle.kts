import org.gradle.api.tasks.testing.Test

plugins {
    id("com.android.library")
}

val repoRoot = rootProject.projectDir.parentFile.parentFile

android {
    namespace = "app.parabole.shared"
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

// JVM tests load the host libparabole_ffi through JNA; the dylib dir comes from cargo metadata.
val hostLibDir = providers.exec {
    workingDir = repoRoot
    commandLine("bash", "scripts/android-host-lib.sh", "dir")
}.standardOutput.asText.map { it.trim() }

tasks.withType<Test>().configureEach {
    dependsOn(":bridge:buildRustHost", ":bridge:generateUniffiKotlin")
    doFirst { systemProperty("jna.library.path", hostLibDir.get()) }
    testLogging { events("failed", "passed", "skipped"); showStandardStreams = false }
}

dependencies {
    api(project(":bridge"))
    val media3 = "1.11.1"
    api("androidx.media3:media3-exoplayer:$media3")
    implementation("androidx.media3:media3-exoplayer-hls:$media3")
    testImplementation("junit:junit:4.13.2")
    testImplementation("net.java.dev.jna:jna:5.19.1")
}
