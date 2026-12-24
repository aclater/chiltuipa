#!/bin/sh
# In the builder: the synthetic library the proof plays from.
set -eu
cd /src
cargo build --release --locked -p chilpa-tui --example library -j "$JOBS"
rm -rf /out/library; mkdir -p /out/library
/target/release/examples/library /out/library/music
