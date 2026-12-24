#!/bin/sh
# Puts the crate into a clone of Chilpa at the commit it was written for.
set -e
here=$(cd "$(dirname "$0")" && pwd)
cd "${1:?a clone of Chilpa}"
git checkout --quiet 13cd9b4b
git apply "$here"/patches/*.patch
cp -r "$here/chilpa-tui" crates/chilpa-tui
# The crate has its own version; the lock file names the workspace's.
perl -0pi -e 's/(name = "chilpa-tui"\nversion = )"0\.1\.5"/$1"0.1.0"/' Cargo.lock
echo "ready: cargo build --release -p chilpa-tui"
