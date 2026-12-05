#!/usr/bin/env bash
# Builds media3's FFmpeg audio decoder extension (LGPL-only FFmpeg) into a local, untracked AAR:
#   apps/android/.local/media3-ffmpeg/media3-ffmpeg-decoder-<media3>.aar
# Recipe: media3 libraries/decoder_ffmpeg/README.md. Needs git, make, curl, the NDK and the SDK.
# Usage: scripts/build-media3-ffmpeg.sh            (run from anywhere)
set -euo pipefail

MEDIA3_TAG="${MEDIA3_TAG:-1.11.1}"
FFMPEG_TAG="${FFMPEG_TAG:-n6.1.7}"
NDK="${NDK:-$(ls -d "$HOME"/Android/Sdk/ndk/* | sort -V | tail -1)}"
HOST_TAG="${HOST_TAG:-darwin-x86_64}"            # linux-x86_64 on Linux; the NDK ships only this one on macOS
API=23                                           # = minSdk of :tv
ABIS=(arm64-v8a armeabi-v7a x86_64)
DECODERS=(ac3 eac3 dca truehd mlp aac mp3 mp2 flac opus vorbis alac)

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WORK="$ROOT/.local/media3-ffmpeg"
SRC="$WORK/media"
MODULE="$SRC/libraries/decoder_ffmpeg/src/main"
OUT="$WORK/media3-ffmpeg-decoder-$MEDIA3_TAG.aar"
mkdir -p "$WORK"

[ -d "$SRC/.git" ] || git clone --quiet --depth 1 --branch "$MEDIA3_TAG" https://github.com/androidx/media.git "$SRC"
[ -d "$MODULE/jni/ffmpeg/.git" ] || git clone --quiet --depth 1 --branch "$FFMPEG_TAG" https://git.ffmpeg.org/ffmpeg.git "$MODULE/jni/ffmpeg"

# Same switches as media3's build_ffmpeg.sh; no --enable-gpl / --enable-version3 / --enable-nonfree, so the result is LGPL-2.1+.
COMMON=(--target-os=android --enable-static --disable-shared --disable-doc --disable-programs --disable-everything
  --disable-avdevice --disable-avformat --disable-swscale --disable-postproc --disable-avfilter --disable-symver
  --enable-swresample --extra-ldexeflags=-pie --disable-v4l2-m2m --disable-vulkan)
for d in "${DECODERS[@]}"; do COMMON+=(--enable-decoder="$d"); done

BIN="$NDK/toolchains/llvm/prebuilt/$HOST_TAG/bin"
JOBS="$(sysctl -n hw.ncpu 2>/dev/null || nproc 2>/dev/null || echo 4)"

build_abi() { # abi arch cpu triple extra...
  local abi=$1 arch=$2 cpu=$3 triple=$4; shift 4
  [ -f "$MODULE/jni/ffmpeg/android-libs/$abi/libavcodec.a" ] && return 0
  ( cd "$MODULE/jni/ffmpeg" && make distclean >/dev/null 2>&1 || true
    ./configure --libdir="android-libs/$abi" --arch="$arch" --cpu="$cpu" --cross-prefix="$BIN/$triple-" \
      --nm="$BIN/llvm-nm" --ar="$BIN/llvm-ar" --ranlib="$BIN/llvm-ranlib" --strip="$BIN/llvm-strip" "$@" "${COMMON[@]}"
    make -j"$JOBS" && make install-libs && make clean >/dev/null )
}
for abi in "${ABIS[@]}"; do
  case "$abi" in
    arm64-v8a)   build_abi "$abi" aarch64 armv8-a "aarch64-linux-android$API" ;;
    armeabi-v7a) build_abi "$abi" arm armv7-a "armv7a-linux-androideabi$API" --extra-cflags="-march=armv7-a -mfloat-abi=softfp" --extra-ldflags="-Wl,--fix-cortex-a8" ;;
    x86_64)      build_abi "$abi" x86_64 x86-64 "x86_64-linux-android$API" --disable-asm ;;
  esac
done

# Package the extension (Java + JNI wrapper) as an AAR with a throwaway Gradle project, using this repo's wrapper.
PROJ="$WORK/aar"
mkdir -p "$PROJ/src/main"
rm -rf "$PROJ/src/main/java" "$PROJ/src/main/jni"
cp -R "$MODULE/java" "$PROJ/src/main/java"
cp -R "$MODULE/jni" "$PROJ/src/main/jni"
cat > "$PROJ/AndroidManifest.xml" <<'XML'
<manifest xmlns:android="http://schemas.android.com/apk/res/android" />
XML
cp "$PROJ/AndroidManifest.xml" "$PROJ/src/main/AndroidManifest.xml"
cat > "$PROJ/settings.gradle.kts" <<'KTS'
pluginManagement { repositories { google(); mavenCentral() } }
dependencyResolutionManagement { repositories { google(); mavenCentral() } }
rootProject.name = "media3-ffmpeg-decoder"
KTS
cat > "$PROJ/build.gradle.kts" <<KTS
plugins { id("com.android.library") version "9.5.3" }
android {
    namespace = "androidx.media3.decoder.ffmpeg"
    compileSdk { version = release(37) { minorApiLevel = 1 } }
    ndkVersion = "$(basename "$NDK")"
    defaultConfig { minSdk = $API; ndk { abiFilters += listOf("arm64-v8a", "armeabi-v7a", "x86_64") } }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
    externalNativeBuild { cmake { path = file("src/main/jni/CMakeLists.txt") } }
    lint { abortOnError = false }
}
dependencies {
    val m = "$MEDIA3_TAG"
    compileOnly("androidx.media3:media3-common:\$m")
    compileOnly("androidx.media3:media3-decoder:\$m")
    compileOnly("androidx.media3:media3-exoplayer:\$m")
    compileOnly("androidx.annotation:annotation:1.9.1")
    compileOnly("com.google.guava:guava:33.4.8-android")
    compileOnly("org.checkerframework:checker-qual:3.49.5")
}
KTS
"$ROOT/gradlew" -p "$PROJ" --no-daemon -q :assembleRelease
cp "$PROJ/build/outputs/aar/media3-ffmpeg-decoder-release.aar" "$OUT"
echo "built $OUT"
