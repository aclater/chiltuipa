#!/bin/sh
# In the builder: the licence list of the crates chilpa-tui links, and the
# licence expression for the rpm. Reads /src (Chilpa with the crate in it).
set -eu
out=/out/licenses
mkdir -p "$out"
cd /src
cargo about generate --locked --manifest-path crates/chilpa-tui/Cargo.toml -c /packaging/licenses/about.toml /packaging/licenses/about.hbs -o "$out/THIRD-PARTY-LICENSES.txt"
cargo about generate --locked --manifest-path crates/chilpa-tui/Cargo.toml -c /packaging/licenses/about.toml --format json 2>/dev/null \
  | jq -r '[.licenses[].id] + ["MIT"] | unique | join(" AND ")' > "$out/expression.txt"
cp /src/LICENSE "$out/LICENSE.chilpa"
cp /repo/LICENSE "$out/LICENSE"
cat "$out/expression.txt"
