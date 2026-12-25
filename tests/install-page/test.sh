#!/bin/bash
# Test of site/install/build.sh against stored answers of GitHub's release API.
#   tests/install-page/test.sh
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd); repo=$(cd "$here/../.." && pwd)
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
fail=0
ok() { echo "PASS: $*"; }
bad() { echo "FAIL: $*"; fail=1; }

# 1. a whole release
"$repo/site/install/build.sh" "$here/release-full.json" "$tmp/full" >/dev/null 2>&1; rc=$?
[ $rc = 0 ] && ok "whole release: status 0" || bad "whole release: status $rc"
page=$tmp/full/index.html
tag=$(jq -r .tag_name "$here/release-full.json"); date=$(jq -r .published_at "$here/release-full.json" | cut -c1-10)
grep -q "Version <strong>${tag#v}</strong>, released $date" "$page" && ok "version and date come from the release" || bad "version and date"
for n in $(jq -r '.assets[] | select(.name != "SHA256SUMS" and (.name | endswith(".rpm") | not)) | .name' "$here/release-full.json"); do
    grep -qF "$n" "$page" && ok "file name $n" || bad "file name $n missing"
    sha=$(jq -r --arg n "$n" '.assets[] | select(.name==$n) | .digest' "$here/release-full.json" | sed 's/^sha256://')
    grep -qF "$sha" "$page" && ok "checksum of $n" || bad "checksum of $n"
done
grep -q "15.4 MB" "$page" && ok "sizes shown" || bad "sizes"
[ ! -e "$tmp/full/MISSING" ] && ok "no MISSING file" || bad "MISSING exists"
# nothing is piped into a shell, nothing comes from elsewhere
grep -Eq '\|[[:space:]]*(sudo[[:space:]]+)?(ba|z|da)?sh\b' "$page" && bad "a pipe into a shell" || ok "no pipe into a shell"
grep -Eq '(src|href)="https?://[^"]*"' <(grep -E '<(script|link|img|iframe)' "$page") && bad "a script, style, font or image from elsewhere" || ok "nothing loaded from elsewhere"
grep -q '<script src' "$page" && bad "external script" || ok "the only script is inline"
grep -qi 'cookie\|analytics' <(grep -v 'No cookies' "$page") && bad "cookie or analytics" || ok "no cookies, no analytics"
grep -q 'lang="en"' "$page" && grep -q 'prefers-color-scheme: dark' "$page" && ok "language and dark mode" || bad "language or dark mode"
# no version stands in the source
if grep -rEn '[0-9]+\.[0-9]+\.[0-9]+' "$repo/site/install/build.sh" "$repo/site/install/config.env" "$repo/site/install/style.css" | grep -v 'WCAG\|1\.1\|0\.3\.50\|glibc' | grep -q .; then bad "a version number stands in the source"; else ok "no version number in the source"; fi

# 2. a release without the AppImage: the line goes, the page is written, the status is 3
"$repo/site/install/build.sh" "$here/release-missing-appimage.json" "$tmp/miss" >/dev/null 2>&1; rc=$?
[ $rc = 3 ] && ok "release without AppImage: status 3 (red)" || bad "release without AppImage: status $rc, wanted 3"
[ -s "$tmp/miss/index.html" ] && ok "the page is still written" || bad "no page"
grep -qx appimage "$tmp/miss/MISSING" && ok "MISSING names the AppImage" || bad "MISSING"
grep -q 'chmod +x' "$tmp/miss/index.html" && bad "an AppImage line is still there" || ok "the AppImage lines are gone"
grep -q 'sudo apt install ./chiltuipa_' "$tmp/miss/index.html" && ok "the deb block is still there" || bad "deb block"

# 3. a file without a checksum counts as missing
jq '(.assets[] | select(.name | endswith(".deb")) | .digest) = null' "$here/release-full.json" > "$tmp/nodigest.json"
"$repo/site/install/build.sh" "$tmp/nodigest.json" "$tmp/nd" >/dev/null 2>&1; rc=$?
[ $rc = 3 ] && grep -q 'no checksum' "$tmp/nd/MISSING" && ok "file without checksum: red" || bad "file without checksum: status $rc"
echo; [ $fail = 0 ] && echo "RESULT: PASS" || echo "RESULT: FAIL"; exit $fail
