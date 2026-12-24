#!/bin/bash
# The text of a release page.
#   release-notes.sh TAG KIND ROADMAP_NOTES TESTED_BLOCK SHA256SUMS REPO
# KIND is rc, demo or final.
set -euo pipefail
tag=$1; kind=$2; notes=$3; tested=$4; sums=$5; repo=$6
case $kind in
    rc) echo "Release candidate of ${tag%-rc*}. Not a release: the final tag follows when this passed and is installed and used by those who asked to test." ;;
    demo) echo "A demo prerelease: the program works, and much is still to come ([roadmap](https://github.com/$repo/blob/main/docs/roadmap.md))." ;;
    final) echo "Release $tag." ;;
esac
echo
echo "## What is new"
echo
if [ -s "$notes" ]; then sed 's/^/- /' "$notes"; else echo "No roadmap line was ticked since the last release; see the [changelog](https://github.com/$repo/blob/$tag/CHANGELOG.md)."; fi
echo
echo "The full list is in the [changelog](https://github.com/$repo/blob/$tag/CHANGELOG.md)."
echo
cat "$tested"
echo
echo "## Files"
echo
echo "Check them with \`sha256sum -c SHA256SUMS\`. Every file also has a build provenance attestation (\`gh attestation verify FILE --repo $repo\`). \`chiltuipa.cdx.json\` is the list of every crate in the build (SBOM, CycloneDX)."
echo
echo '```'
cat "$sums"
echo '```'
