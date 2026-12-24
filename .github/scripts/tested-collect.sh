#!/bin/bash
# Collects what tested-block.sh reads, from GitHub's records of the commit that is released:
# the jobs of every workflow run on the commit (the checks and this release run), this run,
# the pull requests merged since the previous tag with their comments, and the logs of the
# cargo test jobs. Only reads.
#   tested-collect.sh COMMIT RUN_ID PREVIOUS_TAG OUTDIR
# Needs GH_TOKEN (actions: read, pull requests: read) and GITHUB_REPOSITORY.
set -euo pipefail
sha=$1; run=$2; previous=$3; out=$4
repo=$GITHUB_REPOSITORY
mkdir -p "$out/logs"
gh api "repos/$repo/actions/runs/$run" > "$out/run.json"
# Every run on this commit: the jobs of each, in one list.
gh api "repos/$repo/actions/runs?head_sha=$sha&per_page=100" --jq '.workflow_runs[].id' | sort -un > "$out/runs.txt"
: > "$out/jobs.parts"
while read -r id; do
    gh api "repos/$repo/actions/runs/$id/jobs?per_page=100" --paginate >> "$out/jobs.parts"
done < "$out/runs.txt"
jq -s '{jobs: [.[].jobs[]]}' "$out/jobs.parts" > "$out/jobs.json"
# Logs of the test jobs, for the count of tests.
jq -r '.jobs[] | select(.name | startswith("test (")) | select(.conclusion == "success") | .id' "$out/jobs.json" | while read -r id; do
    gh api "repos/$repo/actions/jobs/$id/logs" > "$out/logs/job-$id.log" || rm -f "$out/logs/job-$id.log"
done
since=$(gh api "repos/$repo/commits/$previous" --jq .commit.committer.date)
gh pr list --repo "$repo" --state merged --base main --limit 100 --json number,title,mergedAt,comments \
    --jq "[.[] | select(.mergedAt > \"$since\") | {number, title, comments: [.comments[] | {body}]}]" > "$out/prs.json"
