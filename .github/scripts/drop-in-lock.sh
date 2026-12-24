#!/bin/bash
# patches/0002-lock.patch is generated: Chilpa's Cargo.lock at the pin plus the packages
# our crates add, nothing upgraded. Hand edits and stale hunks are what this replaces.
#
#   drop-in-lock.sh --write [CLONE]   regenerate patches/0002-lock.patch
#   drop-in-lock.sh --check [CLONE]   fail when the file differs from a fresh one
#
# CLONE is an existing clone of Chilpa (left untouched; copied); without it Chilpa is
# cloned from CHILPA_URL (default https://github.com/vicrodh/chilpa).
set -euo pipefail

repo=$(cd "$(dirname "$0")/../.." && pwd)
mode=${1:-}
case "$mode" in --write|--check) ;; *) echo "usage: $0 --write|--check [CLONE]" >&2; exit 2 ;; esac
out="$repo/patches/0002-lock.patch"

work=$(mktemp -d "${RUNNER_TEMP:-/tmp}/drop-in-lock.XXXXXX")
trap 'rm -rf "$work"' EXIT
src=${2:-${CHILPA_URL:-https://github.com/vicrodh/chilpa}}
git clone --quiet "$src" "$work/chilpa"

# setup.sh does the rest: checks out the pin, applies the other patches, copies our crates.
SETUP_SKIP_LOCK=1 sh "$repo/setup.sh" "$work/chilpa" >/dev/null
cd "$work/chilpa"
# Not --locked: Chilpa's pins stay, only our packages are added.
cargo metadata --format-version 1 >/dev/null
git diff --no-ext-diff -- Cargo.lock > "$work/new.patch"
test -s "$work/new.patch" || { echo "drop-in-lock: our crates add nothing to Cargo.lock?" >&2; exit 1; }

if [ "$mode" = --write ]; then
    cp "$work/new.patch" "$out"
    echo "drop-in-lock: wrote patches/0002-lock.patch"
elif ! cmp -s "$work/new.patch" "$out"; then
    echo "patches/0002-lock.patch is out of date: run .github/scripts/drop-in-lock.sh --write" >&2
    diff "$out" "$work/new.patch" | head -20 >&2 || true
    exit 1
else
    echo "drop-in-lock: patches/0002-lock.patch is current"
fi
