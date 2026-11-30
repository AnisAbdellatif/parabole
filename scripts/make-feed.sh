#!/usr/bin/env bash
# Signs the release artifacts and writes the update feed item for this release:
#   UPDATE_SIGNING_KEY="$(cat key.pem)" scripts/make-feed.sh <tag> <artifacts-dir> <out.json>
# Each artifact is signed with ed25519 over its bytes (hex), matching crates/core/src/update/verify.rs.
set -euo pipefail
tag=${1:?tag}
dir=${2:?artifacts dir}
out=${3:?output json}
: "${UPDATE_SIGNING_KEY:?set UPDATE_SIGNING_KEY to the PEM private key}"
repo=${GITHUB_REPOSITORY:-AnisAbdellatif/parabole}
version=${tag#v}

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
printf '%s\n' "$UPDATE_SIGNING_KEY" > "$tmp/key.pem"

assets='{}'
# file glob -> platform key (std::env::consts::OS-ARCH in the app)
for pair in "*-macos-arm64.dmg=macos-aarch64" "*-windows-x64.zip=windows-x86_64" "*-x86_64.AppImage=linux-x86_64"; do
  glob=${pair%%=*}; key=${pair#*=}
  # shellcheck disable=SC2086
  files=$(find "$dir" -maxdepth 1 -name "$glob" | head -2)
  [ "$(printf '%s\n' "$files" | grep -c .)" = 1 ] || { echo "expected exactly one $glob in $dir, got: $files" >&2; exit 1; }
  sig=$(openssl pkeyutl -sign -rawin -inkey "$tmp/key.pem" -in "$files" | od -An -v -tx1 | tr -d ' \n')
  [ "${#sig}" = 128 ] || { echo "bad signature length for $files" >&2; exit 1; }
  url="https://github.com/$repo/releases/download/$tag/$(basename "$files")"
  assets=$(jq -c --arg k "$key" --arg u "$url" --arg s "$sig" '. + {($k): {url: $u, sig: $s}}' <<<"$assets")
done

jq -n --arg v "$version" --arg n "https://github.com/$repo/releases/tag/$tag" --argjson a "$assets" \
  '{version: $v, notes_url: $n, assets: $a}' > "$out"
echo "feed item for $version written to $out"
