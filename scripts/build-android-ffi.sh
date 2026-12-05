#!/usr/bin/env bash
# Throwaway spike: cross-compile parabole-ffi for the three Android ABIs.
set -euo pipefail
cd "$(dirname "$0")/.."

ndk_root="$HOME/Android/Sdk/ndk"
newest="$(ls -1 "$ndk_root" | sort -V | tail -n1)"
[ -n "$newest" ] || { echo "no NDK under $ndk_root" >&2; exit 1; }
export ANDROID_NDK_HOME="$ndk_root/$newest"
echo "NDK: $ANDROID_NDK_HOME"

cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -o target/android-jniLibs \
  build -p parabole-ffi --release

ls -lh target/android-jniLibs/*/libparabole_ffi.so
