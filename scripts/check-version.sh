#!/usr/bin/env bash
# Fails unless Cargo.toml and Cargo.lock agree (and equal the tag/version argument). Prints the version.
set -euo pipefail
cd "$(dirname "$0")/.."

versions=(
  "Cargo.toml=$(sed -nE 's/^version = "(.*)"$/\1/p' Cargo.toml | head -1)"
  "Cargo.lock=$(awk '/^name = "parabole"$/ {getline; gsub(/[^0-9A-Za-z.+-]/, ""); sub(/^version/, ""); print; exit}' Cargo.lock)"
)

first=${versions[0]#*=}
for entry in "${versions[@]}"; do
  if [ -z "${entry#*=}" ] || [ "${entry#*=}" != "$first" ]; then
    echo "manifests disagree or a version is missing: ${versions[*]}" >&2
    exit 1
  fi
done

if [ $# -ge 1 ] && [ "${1#v}" != "$first" ]; then
  echo "version mismatch: wanted ${1#v}, manifests say $first" >&2
  exit 1
fi
echo "$first"
