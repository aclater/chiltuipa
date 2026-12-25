#!/bin/bash
# Screen reader bench. Opt in: not part of cargo test.
#   tests/screen_reader/run.sh            builds the image if missing, runs everything, prints the report path
# Needs podman (rootless is enough). The container has no network.
# Environment: CHILTUIPA_BIN  path of a chiltuipa binary built for Fedora 45 (default: cargo build in the builder image)
#              BENCH_ART      art mode the program starts with (default off; "auto" shows the cover mosaic)
#              BENCH_READER  auto (default), on or off: "off" shows that the checks fail without the mode
#              BENCH_CMD     another program in the terminal, such as "sleep 9999": every check of a spoken word must fail
#              BENCH_KEEP=1   leave the container running for debugging
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
out=${BENCH_OUT:-$root/target/screen-reader}
mkdir -p "$out"
image=chiltuipa-srbench
podman image exists "$image" || podman build -q -t "$image" -f "$here/Containerfile" "$here"
bin=${CHILTUIPA_BIN:-}
if [ -z "$bin" ]; then
  podman image exists chiltuipa-builder || podman build -q -t chiltuipa-builder -f "$root/container/Containerfile" "$root/container"
  podman run --rm -v "$root:/src:z" -v "$out/cargo:/target:z" -e CARGO_TARGET_DIR=/target -w /src chiltuipa-builder \
    cargo build --locked -p chiltuipa --bin chiltuipa --example library
  bin=$out/cargo/debug/chiltuipa
  lib=$out/cargo/debug/examples/library
else
  lib=${CHILTUIPA_LIBRARY_BIN:-$(dirname "$bin")/examples/library}
fi
rm -rf "$out/music" "$out/many" "$out/styles"; "$lib" "$out/music"; "$lib" "$out/many" 40; "$lib" "$out/styles" styles
name=srbench-$$
cleanup() { [ -n "${BENCH_KEEP:-}" ] || podman rm -f "$name" >/dev/null 2>&1 || true; }
trap cleanup EXIT
podman run -d --name "$name" --cpus=2 --memory=4g --network=none -e BENCH_ART="${BENCH_ART:-off}" -e CHILTUIPA_SCREEN_READER="${BENCH_READER:-}" ${BENCH_CMD:+-e BENCH_CMD="$BENCH_CMD"} \
  -v "$here:/bench:ro,z" -v "$bin:/opt/chiltuipa:ro,z" -v "$out/music:/music:ro,z" -v "$out/many:/many:ro,z" -v "$out/styles:/styles:ro,z" \
  "$image" dbus-run-session -- /bench/session.sh >/dev/null
for _ in $(seq 120); do podman exec "$name" test -f /run/bench/ready 2>/dev/null && break; sleep 1; done
sleep 8
rc=0
podman exec "$name" bash /bench/scenarios.sh || rc=$?
podman cp "$name:/run/bench/results/report.md" "$out/report.md" 2>/dev/null || true
podman cp "$name:/run/bench/speech.log" "$out/speech.log" 2>/dev/null || true
echo "report: $out/report.md"
exit $rc
