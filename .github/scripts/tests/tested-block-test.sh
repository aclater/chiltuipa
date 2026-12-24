#!/usr/bin/env bash
# Runs tested-block.sh on fixtures/ and asserts exact figures.
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
fx=$here/tested
s=$here/../tested-block.sh
fail=0
check() { # name, output, expected-substring
  if grep -qF -- "$3" <<<"$2"; then echo "ok   $1"; else echo "FAIL $1: missing: $3"; fail=1; fi
}
absent() {
  if grep -qF -- "$3" <<<"$2"; then echo "FAIL $1: unexpected: $3"; fail=1; else echo "ok   $1"; fi
}

out=$("$s" "$fx/run.json" "$fx/jobs.json" "$fx/prs.json" "$fx/logs")
echo "$out"; echo ---
# 6 completed non-skipped jobs (skipped excluded), 4 succeeded.
check jobs "$out" "- Jobs: 6 jobs completed, 4 succeeded"
# seconds: 600+1800+3600+5400(win)+1200(mac)+900(unknown) = 13500 s = 3.75 h -> 3.8
check hours "$out" "Machine hours: 3.8 hours"
# core s: 600*4+1800*4+3600*4+5400*4+1200*3 = 2400+7200+14400+21600+3600 = 49200 s = 13.67 h -> 13.7
check cores "$out" "Core hours set aside: 13.7 core hours"
check unknown "$out" "(1 jobs not counted: runner size unknown)"
check longest "$out" "Longest continuous run: 90 min 0 s, job \"test (windows-latest)\""
# tests 120 + 30 + 7 = 157
check tests "$out" "Tests: 157 tests passed"
check proof_ok "$out" "Systems proved: proof deb (fresh Ubuntu 24.04)."
check proof_bad "$out" "Systems failed: proof rpm (fresh Fedora 45) (failure)"
# PR 10: 2 reviews 1 CR; PR 11: 1 review 0 CR; PR 12 none. Total 3, 1.
check rev_total "$out" "Reviews: 3 recorded review comments, 1 of them requesting changes"
check rev10 "$out" "PR #10: 2 review(s), 1 requesting changes"
check rev12 "$out" "PR #12: no recorded review"
absent skipped_not_listed "$out" "docs-skipped"

out2=$("$s" "$fx/run.json" "$fx/jobs.json" "$fx/prs.json")
absent no_logs_no_tests "$out2" "Tests:"
check no_logs_keeps_jobs "$out2" "- Jobs: 6 jobs completed"

# Paginated (two concatenated objects) gives the same job count.
out3=$("$s" "$fx/run.json" "$fx/jobs-paged.json" "$fx/prs.json")
check paged "$out3" "- Jobs: 6 jobs completed, 4 succeeded"

# Empty inputs: nothing readable, nothing printed but heading.
echo '{"jobs":[]}' > "$fx/.empty.json"
out4=$("$s" "$fx/run.json" "$fx/.empty.json" <(echo '[]'))
rm -f "$fx/.empty.json"
absent empty_no_jobs "$out4" "Jobs:"
absent empty_no_hours "$out4" "hours"

[ "$fail" -eq 0 ] && echo "ALL PASSED" || { echo "SOME FAILED"; exit 1; }
