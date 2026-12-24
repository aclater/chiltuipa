#!/bin/bash
# Tests of rc-gate.sh in a throwaway repository.
set -euo pipefail
gate=$(cd "$(dirname "$0")/.." && pwd)/rc-gate.sh
dir=$(mktemp -d); trap 'rm -rf "$dir"' EXIT
cd "$dir"
git init -q .; git config user.name t; git config user.email t@example.invalid
printf 'version = "0.1.1-rc.1"\nfn main() {}\n## [Unreleased]\n' > a.txt
git add .; git commit -q -m rc; git tag rc
printf 'version = "0.1.1"\nfn main() {}\n## 0.1.1 (2026-12-30)\n' > a.txt
git commit -qam version-only; git tag good
printf 'version = "0.1.1"\nfn main() { evil() }\n## 0.1.1 (2026-12-30)\n' > a.txt
git commit -qam code; git tag bad
failures=0
if "$gate" rc good 0.1.1 >/dev/null; then echo "ok:   version lines only"; else echo "FAIL: version lines only"; failures=1; fi
if out=$("$gate" rc bad 0.1.1); then echo "FAIL: code change passed"; failures=1; elif grep -q 'evil' <<< "$out"; then echo "ok:   a code change stops it and is shown"; else echo "FAIL: not shown"; failures=1; fi
exit $failures
