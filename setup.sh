#!/bin/sh
# Puts the crate into a clone of Chilpa at the commit it was written for.
set -e
here=$(cd "$(dirname "$0")" && pwd)
cd "${1:?a clone of Chilpa}"
git checkout --quiet 13cd9b4b
git apply "$here"/patches/*.patch
cp -r "$here/chiltuipa" crates/chiltuipa
cp -r "$here/chilpa-copies" crates/chilpa-copies
cp -r "$here/chilpa-resume" crates/chilpa-resume
cp -r "$here/chilpa-media" crates/chilpa-media
cp -r "$here/chilpa-ratings" crates/chilpa-ratings
cp -r "$here/chilpa-remote" crates/chilpa-remote
cp -r "$here/chilpa-serverlist" crates/chilpa-serverlist
cp -r "$here/chilpa-tui-serverlist" crates/chilpa-tui-serverlist
echo "ready: cargo build --release -p chiltuipa"
