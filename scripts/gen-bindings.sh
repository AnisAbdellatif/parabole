#!/usr/bin/env bash
# Throwaway spike: generate Kotlin and Swift bindings from the host build.
set -euo pipefail
cd "$(dirname "$0")/.."

tdir="$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys;print(json.load(sys.stdin)["target_directory"])')"
cargo build -p parabole-ffi
for lang in kotlin swift; do
  cargo run -p parabole-ffi --bin uniffi-bindgen -- generate \
    --library "$tdir"/debug/libparabole_ffi.dylib \
    --language "$lang" --out-dir "$tdir/uniffi/$lang"
done
find $tdir/uniffi -type f
