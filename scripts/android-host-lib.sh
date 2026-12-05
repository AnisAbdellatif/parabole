#!/usr/bin/env bash
# Host (macOS) libparabole_ffi for the JVM unit tests and the generated Kotlin bindings.
#   android-host-lib.sh build            cargo build -p parabole-ffi (debug)
#   android-host-lib.sh dir              print the directory holding libparabole_ffi.dylib
#   android-host-lib.sh kotlin <outdir>  generate the Kotlin bindings (scripts/gen-bindings.sh) into <outdir>
set -euo pipefail
cd "$(dirname "$0")/.."

tdir="$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys;print(json.load(sys.stdin)["target_directory"])')"

case "${1:-}" in
  build) cargo build -p parabole-ffi >&2 ;;
  dir) echo "$tdir/debug" ;;
  kotlin)
    out="${2:?outdir}"
    bash scripts/gen-bindings.sh >&2
    rm -rf "$out" && mkdir -p "$out"
    cp -R "$tdir/uniffi/kotlin/." "$out/"
    # Workaround: the exported `close()` of ParaboleCore/PlaySession collides with the generated AutoCloseable.close().
    python3 - "$out/uniffi/parabole_ffi/parabole_ffi.kt" <<'PY'
import re, sys
path = sys.argv[1]
src = open(path).read()
auto = re.compile(r"[ \t]*@Synchronized\n[ \t]*override fun close\(\) \{\n[ \t]*this\.destroy\(\)\n[ \t]*\}\n")
for cls in ("ParaboleCore", "PlaySession"):
    i = src.index("open class " + cls + ":")
    m = auto.search(src, i)
    src = src[:m.start()] + src[m.end():]
open(path, "w").write(src)
PY
    ;;
  *) echo "usage: $0 build|dir|kotlin <outdir>" >&2; exit 2 ;;
esac
