#!/bin/bash
# The report job of chilpa-watch.yml: opens or updates issues in THIS repository from the
# result files of the jobs that ran Chilpa's code. Those files are untrusted: nothing in
# them is executed or sourced, the few values read are matched against strict patterns, and
# every text that reaches an issue is neutralised (no @-mention, no reference or URL that
# would link into another repository, no markdown that can leave its code block).
# Needs GH_TOKEN, GH_REPO and RUN_URL; reads result/*.env, result/*.log, result/roadmap.state.
set -euo pipefail
shopt -s nullglob

# Text from Chilpa for an issue: ASCII and tabs/newlines only, no backticks (so the fixed
# fence below cannot be closed from inside), no '<' (so no fake marker or HTML), no
# '://' (no URL), no '@', no owner/repo#N and no #N.
sanitize() {
  tr -cd '\11\12\40-\176' |
    sed -E 's/`/'"'"'/g; s/</(lt)/g; s/@/(at)/g; s#://#[:]//#g; s/www\./www[.]/g; s/[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+#[0-9]+/(reference removed)/g; s/#([0-9])/# \1/g'
}

# Value of KEY from a result file, only if it matches the pattern; empty otherwise.
field() { # file key pattern
  sed -n -E "s/^$2=($3)\$/\1/p" "$1" | head -n1
}

fence='```'
gh label create chilpa-watch --description "A newer Chilpa breaks the build" --color FBCA04 2>/dev/null || true

seen=""
errors=0
for variant in release main; do
  envfile="result/$variant.env"
  [ -f "$envfile" ] && [ ! -L "$envfile" ] || continue
  tag=$(field "$envfile" TAG '[A-Za-z0-9._-]{1,40}')
  rev=$(field "$envfile" REV '[0-9a-f]{12}')
  pinned=$(field "$envfile" PINNED '[0-9a-f]{7,40}')
  status=$(field "$envfile" STATUS 'pass|fail|unchanged|error')
  forced=$(field "$envfile" FORCED 'true|false')
  if [ -z "$tag" ] || [ -z "$rev" ] || [ -z "$pinned" ] || [ -z "$status" ]; then
    echo "::warning::result file of $variant is incomplete, skipped"
    continue
  fi
  echo "$variant: $tag $rev $status"
  if [ "$status" = error ]; then
    # Not a break of Chilpa, but the watch did not watch: the job goes red, so a lasting error
    # cannot hide behind a green run.
    echo "::error::$variant: the watch could not test this variant (network or setup failure)"
    errors=$((errors + 1))
  fi
  [ "$status" = fail ] || continue
  case " $seen " in *" $rev "*) echo "$rev already handled in this run"; continue ;; esac
  seen="$seen $rev"
  logfile="result/$variant.log"
  log=""
  if [ -f "$logfile" ] && [ ! -L "$logfile" ]; then log=$(tail -c 6000 "$logfile" | sanitize); fi
  title="Chilpa ${tag} (${rev}) breaks the build"
  [ "$forced" = true ] && title="[test] $title"
  body=$(printf 'chiltuipa does not build or pass its tests against Chilpa %s (%s, revision %s; pinned here: %s).\n\nRun: %s\n\n%s\n%s\n%s\n' "$variant" "$tag" "$rev" "$pinned" "$RUN_URL" "$fence" "$log" "$fence")
  # Open and closed: a closed issue for the same revision is the owner's answer, it is not
  # opened again.
  found=$(gh issue list --label chilpa-watch --state all --search "${rev} in:title" --json number,state --jq '.[0] // empty | "\(.number) \(.state)"')
  if [ -n "$found" ]; then
    n=${found% *}
    if [ "${found#* }" = OPEN ]; then gh issue comment "$n" --body "$body"; else echo "issue $n for $rev is closed, left alone"; fi
  else
    gh issue create --title "$title" --label chilpa-watch --body "$body"
  fi
done

# The roadmap entries of Chilpa (control API, hive mode).
statefile=result/roadmap.state
if [ -f "$statefile" ] && [ ! -L "$statefile" ] && [ -s "$statefile" ]; then
  state=$(head -c 4000 "$statefile" | sanitize)
  hash=$(printf '%s' "$state" | sha256sum | cut -c1-16)
  title="Chilpa roadmap: control API and hive mode"
  body=$(printf 'State of the two roadmap entries and of the docs pages about them in Chilpa main:\n\n%s\n%s\n%s\n\nRun: %s\n\n<!-- roadmap-state:%s -->\n' "$fence" "$state" "$fence" "$RUN_URL" "$hash")
  n=$(gh issue list --label chilpa-watch --state all --search "\"$title\" in:title" --json number --jq '.[0].number // empty')
  if [ -z "$n" ]; then
    gh issue create --title "$title" --label chilpa-watch --body "$(printf 'First state seen. Later changes are added as comments.\n\n%s' "$body")"
  else
  # Our own marker only: a whole line, the last one of the last body that has one. The
  # state text cannot hold such a line ('<' is removed from it).
  last=$(gh issue view "$n" --json body,comments --jq '[.body, (.comments[].body)] | map(split("\n")[] | select(test("^<!-- roadmap-state:[0-9a-f]{16} -->\r?$")) | capture("roadmap-state:(?<h>[0-9a-f]{16})").h) | last // empty')
  echo "last seen $last, now $hash"
  if [ "$last" != "$hash" ]; then
    gh issue comment "$n" --body "$(printf 'The state changed.\n\n%s' "$body")"
  fi
  fi
fi

if [ "$errors" -ne 0 ]; then exit 1; fi
