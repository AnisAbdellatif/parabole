#!/usr/bin/env bash
# Sets the version in Cargo.toml and Cargo.lock and names the CHANGELOG's Unreleased notes after it:
#   scripts/set-version.sh 1.2.0          (stable, on main)
#   scripts/set-version.sh 1.2.0-beta.1   (beta, on dev)
# The perl programs read $ENV{V}; single quotes keep the shell out of them.
# shellcheck disable=SC2016
set -euo pipefail
cd "$(dirname "$0")/.."

v=${1:-}
semver='^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?$'
[[ $v =~ $semver ]] || { echo "usage: $0 <semver>  (got '$v')" >&2; exit 2; }

grep -qxF "## $v" CHANGELOG.md || grep -qx '## Unreleased' CHANGELOG.md ||
  { echo "CHANGELOG.md has no '## Unreleased' heading to rename" >&2; exit 1; }

set_first() { V="$v" perl -0pi -e "$1" "$2"; }

set_first 's/^version = ".*"$/version = "$ENV{V}"/m' Cargo.toml
set_first 's/(name = "parabole"\nversion = ")[^"]*/$1$ENV{V}/' Cargo.lock
grep -qxF "## $v" CHANGELOG.md || set_first 's/^## Unreleased$/## $ENV{V}/m' CHANGELOG.md

scripts/check-version.sh "$v" >/dev/null
echo "version set to $v"
