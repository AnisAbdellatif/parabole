#!/usr/bin/env bash
# Throwaway spike: assemble apps/apple/ParaboleFFI.xcframework (iOS + tvOS, device + sim) and copy generated Swift.
# Run scripts/build-apple.sh and scripts/gen-bindings.sh first.
set -euo pipefail
cd "$(dirname "$0")/.."

tdir="$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys;print(json.load(sys.stdin)["target_directory"])')"
out=apps/apple
hdr="$(mktemp -d)"
trap 'rm -rf "$hdr"' EXIT
cp "$tdir/uniffi/swift/parabole_ffiFFI.h" "$hdr/"
cp "$tdir/uniffi/swift/parabole_ffiFFI.modulemap" "$hdr/module.modulemap"

args=()
for t in aarch64-apple-ios aarch64-apple-ios-sim aarch64-apple-tvos aarch64-apple-tvos-sim; do
  args+=(-library "$tdir/$t/release/libparabole_ffi.a" -headers "$hdr")
done
rm -rf "$out/ParaboleFFI.xcframework"
xcodebuild -create-xcframework "${args[@]}" -output "$out/ParaboleFFI.xcframework"

mkdir -p "$out/Generated"
cp "$tdir/uniffi/swift/parabole_ffi.swift" "$out/Generated/"
du -sh "$out"/ParaboleFFI.xcframework/*/
