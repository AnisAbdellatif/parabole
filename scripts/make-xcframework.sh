#!/usr/bin/env bash
# Assemble apps/apple/ParaboleFFI.xcframework (macOS + iOS + tvOS) and copy generated Swift into ParaboleKit.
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
for t in aarch64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim aarch64-apple-tvos aarch64-apple-tvos-sim; do
  args+=(-library "$tdir/$t/release/libparabole_ffi.a" -headers "$hdr")
done
rm -rf "$out/ParaboleFFI.xcframework"
xcodebuild -create-xcframework "${args[@]}" -output "$out/ParaboleFFI.xcframework"

swift_out="$out/ParaboleKit/Sources/ParaboleFFIBindings"
mkdir -p "$swift_out"
cp "$tdir/uniffi/swift/parabole_ffi.swift" "$swift_out/"
du -sh "$out"/ParaboleFFI.xcframework/*/
