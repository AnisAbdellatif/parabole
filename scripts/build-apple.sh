#!/usr/bin/env bash
# Build parabole-ffi static libraries for macOS host (tests), iOS, and tvOS.
set -euo pipefail
cd "$(dirname "$0")/.."

export IPHONEOS_DEPLOYMENT_TARGET=17.0
export TVOS_DEPLOYMENT_TARGET=17.0
export MACOSX_DEPLOYMENT_TARGET=14.0

echo "nightly: $(rustc +nightly --version)"
rustup target add aarch64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim
rustup component add rust-src --toolchain nightly

for t in aarch64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim; do
  cargo build -p parabole-ffi --release --target "$t"
done
# tvOS targets are tier 3: no prebuilt std, so build-std on nightly.
for t in aarch64-apple-tvos aarch64-apple-tvos-sim; do
  cargo +nightly build -Zbuild-std=std,panic_abort -p parabole-ffi --release --target "$t"
done

tdir="$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys;print(json.load(sys.stdin)["target_directory"])')"
ls -lh "$tdir"/*-apple-*/release/libparabole_ffi.a
