#!/bin/bash
# The suite under cargo-llvm-cov, the reports, and the floor that only rises (.github/coverage-floor).
set -euo pipefail
cargo llvm-cov --locked --no-report
cargo llvm-cov report --lcov --output-path lcov.info
cargo llvm-cov report --json --summary-only --output-path summary.json
cargo llvm-cov report --html --output-dir coverage-html
cargo llvm-cov report --summary-only | tee summary.txt

if [ "$GITHUB_EVENT_NAME" = pull_request ]; then
    # Compared with the floor on main, so that a change cannot lower it to pass.
    git fetch --quiet --no-tags origin main
    if main_floor=$(git show origin/main:.github/coverage-floor 2>/dev/null | sed -n 1p | tr -d '[:space:]'); then
      floor=$(sed -n 1p .github/coverage-floor | tr -d '[:space:]')
      echo "floor on main ${main_floor}, in this change ${floor}"
      if awk -v n="$floor" -v m="$main_floor" 'BEGIN { exit !(n + 0 < m + 0) }'; then
        echo "::error::.github/coverage-floor goes down (${main_floor} on main, ${floor} here); it may only rise"
        exit 1
      fi
    else
      echo "no floor file on main yet"
    fi
fi

floor=$(sed -n 1p .github/coverage-floor | tr -d '[:space:]')
cov=$(jq -r '.data[0].totals.lines.percent' summary.json)
# Rounded down to one decimal: the floor is a fraction too, so no slack builds up.
tenth=$(awk -v c="$cov" 'BEGIN { printf "%.1f", int(c * 10) / 10 }')
{
  echo "## Coverage"
  echo
  echo "Line coverage **${cov} %**, floor **${floor} %**."
  echo
  echo '```'
  cat summary.txt
  echo '```'
} >> "$GITHUB_STEP_SUMMARY"
echo "line coverage ${cov} %, floor ${floor} %"
if awk -v c="$cov" -v f="$floor" 'BEGIN { exit !(c + 0 < f + 0) }'; then
  echo "::error::line coverage ${cov} % is below the floor of ${floor} % (.github/coverage-floor)"
  exit 1
fi
if [ "$GITHUB_REF" = refs/heads/main ] && awk -v t="$tenth" -v f="$floor" 'BEGIN { exit !(t + 0 > f + 0) }'; then
  echo "::notice::coverage has grown: commit ${tenth} to .github/coverage-floor (now ${floor})"
  echo "Suggested new floor: **${tenth}** (write it to .github/coverage-floor)." >> "$GITHUB_STEP_SUMMARY"
fi
