#!/bin/sh
# Puts the crate into a clone of Chilpa at the commit it was written for.
set -e
here=$(cd "$(dirname "$0")" && pwd)
cd "${1:?a clone of Chilpa}"
git checkout --quiet 13cd9b4b
git apply "$here"/patches/*.patch
cp -r "$here/chiltuipa" crates/chiltuipa
for c in "$here"/crates/*; do cp -r "$c" crates/; done
echo "ready: cargo build --release -p chiltuipa"
