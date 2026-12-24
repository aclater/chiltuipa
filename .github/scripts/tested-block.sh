#!/usr/bin/env bash
# tested-block.sh RUN_JSON JOBS_JSON PRS_JSON [LOGS_DIR]
# Prints the "## Tested before release" markdown block, counted from GitHub's
# job records. A figure that cannot be read is left out, never guessed.
#
# Cores table (cores set aside per runner label; public-repo hosted runners):
#   ubuntu-24.04, ubuntu-latest, ubuntu-24.04-arm = 4
#   windows-latest, windows-2025, windows-2022    = 4
#   macos-latest                                  = 3
# A job whose labels match none of these is left out of the core-hours sum.
set -euo pipefail

if [ "$#" -lt 3 ] || [ "$#" -gt 4 ]; then
  echo "usage: $0 RUN_JSON JOBS_JSON PRS_JSON [LOGS_DIR]" >&2
  exit 2
fi
run_json=$1 jobs_json=$2 prs_json=$3 logs_dir=${4:-}
for f in "$run_json" "$jobs_json" "$prs_json"; do
  [ -r "$f" ] || { echo "cannot read $f" >&2; exit 2; }
done

# Jobs: slurp so concatenated paginated pages work; flatten to one array.
jobs=$(jq -s '[.[] | (.jobs // [])[]]' "$jobs_json")

# Analyse jobs in one jq pass.
stats=$(jq -r '
  def cores:
    ([.labels[]? | {"ubuntu-24.04":4,"ubuntu-latest":4,"ubuntu-24.04-arm":4,
       "windows-latest":4,"windows-2025":4,"windows-2022":4,"macos-latest":3}[.]]
     | map(select(. != null)) | first);
  def dur: if (.started_at and .completed_at)
    then ((.completed_at|fromdateiso8601) - (.started_at|fromdateiso8601)) else null end;
  [.[] | select(.status == "completed" and .conclusion != "skipped")] as $ran
  | [$ran[] | select(dur != null) | . + {d: dur, c: cores}] as $t
  | {
    ran: ($ran|length),
    ok: ([$ran[] | select(.conclusion == "success")]|length),
    timed: ($t|length),
    secs: ([$t[].d] | add // 0),
    coresecs: ([$t[] | select(.c != null) | .d * .c] | add // 0),
    nocores: ([$t[] | select(.c == null)] | length),
    longest: ($t | max_by(.d) // null),
    proofs: [$ran[] | select(.name | startswith("proof ")) | {name, conclusion}]
  }' <<<"$jobs")

ran=$(jq '.ran' <<<"$stats")
echo "## Tested before release"
echo
if [ "$ran" -gt 0 ]; then
  ok=$(jq '.ok' <<<"$stats")
  echo "- Jobs: $ran jobs completed, $ok succeeded (matrix jobs counted one by one; skipped jobs not counted)."
fi
timed=$(jq '.timed' <<<"$stats")
if [ "$timed" -gt 0 ]; then
  hours=$(jq -r '.secs/3600 | . * 10 | round / 10 | tostring | if test("\\.") then . else .+".0" end' <<<"$stats")
  echo "- Machine hours: $hours hours of runner time, summed over all jobs."
  nocores=$(jq '.nocores' <<<"$stats")
  counted=$((timed - nocores))
  if [ "$counted" -gt 0 ]; then
    ch=$(jq -r '.coresecs/3600 | . * 10 | round / 10 | tostring | if test("\\.") then . else .+".0" end' <<<"$stats")
    line="- Core hours set aside: $ch core hours (job time x cores of the runner)."
    [ "$nocores" -gt 0 ] && line="$line ($nocores jobs not counted: runner size unknown)"
    echo "$line"
  fi
  jq -r '.longest | "- Longest continuous run: \(.d/60|floor) min \(.d%60|floor) s, job \"\(.name)\"."' <<<"$stats"
fi

# Tests from cargo logs.
if [ -n "$logs_dir" ] && [ -d "$logs_dir" ]; then
  shopt -s nullglob
  logs=("$logs_dir"/*.log)
  if [ "${#logs[@]}" -gt 0 ]; then
    n=$(cat "${logs[@]}" | grep -E 'test result: ok\. [0-9]+ passed' |
      sed -E 's/.*test result: ok\. ([0-9]+) passed.*/\1/' |
      awk '{s+=$1; c++} END{if(c>0) print s}')
    [ -n "$n" ] && echo "- Tests: $n tests passed (cargo test, summed over all test binaries and jobs)."
  fi
fi

# Systems proved.
if [ "$(jq '.proofs|length' <<<"$stats")" -gt 0 ]; then
  okp=$(jq -r '[.proofs[]|select(.conclusion=="success")|.name]|join("; ")' <<<"$stats")
  badp=$(jq -r '[.proofs[]|select(.conclusion!="success")|"\(.name) (\(.conclusion))"]|join("; ")' <<<"$stats")
  [ -n "$okp" ] && echo "- Systems proved: $okp."
  [ -n "$badp" ] && echo "- Systems failed: $badp."
fi

# Reviews.
if [ "$(jq 'length' "$prs_json")" -gt 0 ]; then
  jq -r '
    def rv: [(.comments // [])[] | select((.body // "") | test("^(Security|General) review of [0-9a-f]{7,40}"))];
    (map(. + {r: rv}) ) as $p
    | ($p | map(.r|length) | add) as $tot
    | ($p | map([.r[] | select(.body | contains("CHANGES REQUESTED"))] | length) | add) as $cr
    | "- Reviews: \($tot) recorded review comments, \($cr) of them requesting changes.",
      ($p[] | if (.r|length) > 0
        then "  - PR #\(.number): \(.r|length) review(s), \([.r[]|select(.body|contains("CHANGES REQUESTED"))]|length) requesting changes"
        else "  - PR #\(.number): no recorded review" end)
  ' "$prs_json"
fi
