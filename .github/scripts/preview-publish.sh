#!/bin/bash
# Swaps the files of the rolling preview release in one step.
#   preview-publish.sh TAG COMMIT NOTES_FILE FILE...
# Needs GH_TOKEN and GITHUB_REPOSITORY. How it works:
#  1. the new release is made as a draft (nobody sees a draft) and every file is
#     uploaded to it under its final name; a failure here leaves the old release as it was;
#  2. the tag is moved to the new commit (moving a tag changes no download);
#  3. the old release is deleted and the draft published, two calls one after the
#     other. This is the only gap: for about a second the download links answer 404.
# A build that fails never gets here, so the old files stay.
set -euo pipefail
tag=$1; commit=$2; notes=$3; shift 3
repo=$GITHUB_REPOSITORY

draft=$(gh api "repos/$repo/releases" -f tag_name="$tag" -f target_commitish="$commit" -f name="chiltuipa preview" \
    -F draft=true -F prerelease=true -f make_latest=false -F body=@"$notes" --jq .id)
echo "draft release $draft"
cleanup() { [ -z "${draft:-}" ] || gh api -X DELETE "repos/$repo/releases/$draft" >/dev/null 2>&1 || true; }
trap cleanup EXIT
for f in "$@"; do
    gh api --method POST -H "Content-Type: application/octet-stream" \
        "https://uploads.github.com/repos/$repo/releases/$draft/assets?name=$(basename "$f")" --input "$f" >/dev/null
    echo "uploaded $(basename "$f")"
done
want=$#
have=$(gh api "repos/$repo/releases/$draft" --jq '[.assets[] | select(.state == "uploaded")] | length')
[ "$have" = "$want" ] || { echo "the draft has $have of $want files"; exit 1; }

# Tag first: it changes no download.
if gh api "repos/$repo/git/ref/tags/$tag" >/dev/null 2>&1; then
    gh api -X PATCH "repos/$repo/git/refs/tags/$tag" -f sha="$commit" -F force=true >/dev/null
else
    gh api -X POST "repos/$repo/git/refs" -f ref="refs/tags/$tag" -f sha="$commit" >/dev/null
fi
old=$(gh api "repos/$repo/releases/tags/$tag" --jq .id 2>/dev/null || true)
swapped=$(date +%s.%N)
[ -z "$old" ] || gh api -X DELETE "repos/$repo/releases/$old" >/dev/null
gh api -X PATCH "repos/$repo/releases/$draft" -F draft=false -F prerelease=true -f make_latest=false >/dev/null
done_at=$(date +%s.%N)
draft=""
echo "swapped; links answered 404 for $(echo "$done_at - $swapped" | bc) s"
