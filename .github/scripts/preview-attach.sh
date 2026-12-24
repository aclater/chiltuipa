#!/bin/bash
# Adds a file that was built later (the Flatpak bundle) to the published preview,
# when that preview is still the build of the same commit, and renews the
# checksums and the text.
#   preview-attach.sh TAG COMMIT FILE PRS_JSON RUN SINCE_TAG
# Needs GH_TOKEN and GITHUB_REPOSITORY. For a moment during the upload SHA256SUMS
# (replaced with --clobber: delete, then upload) is missing from the release.
set -euo pipefail
tag=$1; commit=$2; file=$3; prs=$4; run=$5; since=$6
repo=$GITHUB_REPOSITORY
here=$(cd "$(dirname "$0")" && pwd)
body=$(gh api "repos/$repo/releases/tags/$tag" --jq .body)
case $body in
  *"<!-- commit: $commit -->"*) ;;
  *) echo "the preview is no longer the build of $commit: not attaching"; exit 0 ;;
esac
work=$(mktemp -d)
gh release download "$tag" --repo "$repo" -p SHA256SUMS -D "$work"
( cd "$(dirname "$file")" && sha256sum "$(basename "$file")" ) >> "$work/SHA256SUMS"
"$here/preview-notes.sh" "$prs" "$work/SHA256SUMS" "$commit" "$run" "$since" "$repo" > "$work/notes.md"
gh release upload "$tag" --repo "$repo" --clobber "$file" "$work/SHA256SUMS"
gh release edit "$tag" --repo "$repo" --notes-file "$work/notes.md" --prerelease --latest=false
echo "attached $(basename "$file")"
