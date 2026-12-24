#!/bin/bash
# Clones Chilpa at the pinned commit into BUILD/chilpa with the same file times
# every run, so that a restored target folder is still valid for its crates
# (cargo rebuilds a crate whose source files are newer than its last build).
#   prepare-chilpa.sh BUILD_FOLDER
set -euo pipefail
work=${1:?build folder}
rev=$(sed -n 's/^chilpa-api = .*rev = "\([0-9a-f]*\)".*/\1/p' Cargo.toml)
test -n "$rev"
mkdir -p "$work"
rm -rf "$work/chilpa"
git clone --quiet https://github.com/vicrodh/chilpa.git "$work/chilpa"
git -C "$work/chilpa" checkout --quiet "$rev"
git -C "$work/chilpa" ls-files -z | (cd "$work/chilpa" && xargs -0 touch -h -d "2026-01-01T00:00:00Z")
echo "Chilpa at $rev"
