#!/bin/bash
# The roadmap check of a release, with its inputs read from the repository and GitHub, and the
# part of the release notes that comes from the roadmap.
#   roadmap-release.sh VERSION PREVIOUS_TAG
# VERSION is the release without "v" and without "-rc.N"; PREVIOUS_TAG is the last release tag
# (the roadmap is compared with its roadmap). Needs GH_TOKEN (issues: read), a checkout with the
# tags, and the commit to release checked out. Writes roadmap-notes.txt: the lines ticked since.
# Stops with the lines that break a rule (exit 1) before anything is published.
set -euo pipefail
version=${1:?version}; previous=${2:?previous tag}
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
gh issue list --state all --limit 1000 --json number,state --jq '.[] | "\(.number) \(.state | ascii_downcase)"' > "$work/issues.txt"
git log --format=%s "$previous..HEAD" > "$work/subjects.txt"
# The first release with a roadmap has nothing to compare with: no notes, and every ticked
# line is taken as it is (only its "since" text is checked).
if git show "$previous:docs/roadmap.md" > "$work/old.md" 2>/dev/null; then
    old=(--old "$work/old.md" --version "$version")
    "$here/roadmap-check.sh" notes --roadmap docs/roadmap.md --old "$work/old.md" > roadmap-notes.txt
else
    echo "$previous has no docs/roadmap.md: no release notes from the roadmap, no comparison"
    old=()
    : > roadmap-notes.txt
fi
"$here/roadmap-check.sh" release --roadmap docs/roadmap.md --issues "$work/issues.txt" \
    --subjects "$work/subjects.txt" "${old[@]}"
