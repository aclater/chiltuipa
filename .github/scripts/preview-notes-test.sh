#!/bin/bash
# Self-test of preview-notes.sh on a saved list of pull requests.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
sums=$(mktemp); trap 'rm -f "$sums"' EXIT
echo "abc123  chiltuipa-x86_64.rpm" > "$sums"
out=$("$here/preview-notes.sh" "$here/fixtures/prs.json" "$sums" 0123456789abcdef 7 v0.1.0-demo.3 aclater/chiltuipa)
check() { grep -qF -- "$1" <<< "$out" || { echo "FAIL: missing: $1"; echo "$out"; exit 1; }; }
check '- docs: guide ([#4](https://example.invalid/4))'
check '  How to try: Press `q` twice.'
check '  The order stays.'
check 'abc123  chiltuipa-x86_64.rpm'
check "<!-- commit: 0123456789abcdef -->"
check 'Preview build of `01234567`'
# newest first; a pull request without a section gets the title only; no section text leaks in
[ "$(grep -n -- '- docs: guide' <<< "$out" | cut -d: -f1)" -lt "$(grep -n -- '- fix(queue)' <<< "$out" | cut -d: -f1)" ] || { echo "FAIL: order"; exit 1; }
! grep -qF 'none' <<< "$out" || { echo "FAIL: next section leaked"; exit 1; }
! grep -A1 -F -- '- docs: guide' <<< "$out" | grep -q 'How to try' || { echo "FAIL: title-only"; exit 1; }
echo "preview-notes.sh: self-test passed"
