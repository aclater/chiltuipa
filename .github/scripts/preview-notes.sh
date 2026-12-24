#!/bin/bash
# The text of the preview release: what is new since the last demo tag, from the
# titles of the merged pull requests, each with its "How to try" section when the
# pull request has one, then the checksums.
#   preview-notes.sh PRS.json SHA256SUMS COMMIT RUN SINCE_TAG REPO
# PRS.json is the output of: gh pr list --state merged --json number,title,body,url,mergedAt
set -euo pipefail
prs=$1; sums=$2; commit=$3; run=$4; since=$5; repo=$6
max=15

echo "<!-- commit: $commit -->"
echo "Preview build of \`${commit:0:8}\` (run $run). It is not a release: it is the newest main that passed all checks, replaced after every merge."
echo
echo "Install or upgrade (Fedora): \`sudo dnf install https://github.com/$repo/releases/download/preview/chiltuipa-x86_64.rpm\`"
echo "Debian and Ubuntu: download \`chiltuipa_amd64.deb\`, then \`sudo apt install ./chiltuipa_amd64.deb\`."
echo "Any Linux: \`chiltuipa-x86_64-linux.tar.gz\`. The Flatpak bundle \`chiltuipa-x86_64.flatpak\` follows when its build is done."
echo "\`chiltuipa --version\` shows the commit."
echo
echo "## New since $since"
echo
jq -r --argjson max "$max" '
  def howto:
    ((.body // "") | gsub("\r"; "") | split("\n")) as $lines
    | reduce $lines[] as $x ({on: false, out: []};
        if ($x | test("^#{1,6}[ \t]*how to try"; "i")) then .on = true
        elif ($x | test("^#{1,6}[ \t]")) then .on = false
        elif .on then .out += [$x] else . end)
    | .out | join("\n") | gsub("^\\s+|\\s+$"; "");
  sort_by(.mergedAt) | reverse
  | (.[0:$max][] |
      "- \(.title) ([#\(.number)](\(.url)))"
      + (howto as $h | if $h == "" then "" else "\n  How to try: " + ($h | split("\n") | join("\n  ")) end)),
    (if length > $max then "- and \(length - $max) more merged pull requests" else empty end),
    (if length == 0 then "Nothing merged since then." else empty end)
' "$prs"
echo
echo "## Checksums (SHA-256)"
echo
echo '```'
cat "$sums"
echo '```'
echo
echo "Every file has a build provenance attestation: \`gh attestation verify FILE --repo $repo\`."
