#!/bin/bash
# Builds and tests chiltuipa against another Chilpa commit than the pinned one, in a scratch
# copy of the repository (nothing is committed). Chilpa is only cloned by git, read-only.
# Usage: chilpa-watch.sh release|main
# Writes result/<variant>.env (REV, TAG, STATUS) and result/<variant>.log for the report job.
set -euo pipefail

variant=${1:?release or main}
url=$(grep -m1 -oE 'https://github.com/[^"]+/chilpa' Cargo.toml)
old=$(grep -m1 -oE 'chilpa", rev = "[0-9a-f]+"' Cargo.toml | grep -oE '[0-9a-f]{7,40}')

case "$variant" in
  release)
    tag=$(git ls-remote --tags --refs "$url" | sed -E 's|.*refs/tags/||' | grep -E '^v?[0-9]+\.[0-9]+\.[0-9]+$' | sort -V | tail -n1)
    rev=$(git ls-remote "$url" "refs/tags/$tag" | cut -f1)
    ;;
  main)
    tag=main
    rev=$(git ls-remote "$url" HEAD | cut -f1)
    ;;
  *) echo "unknown variant $variant" >&2; exit 2 ;;
esac
[ -n "$rev" ] || { echo "no revision found for $variant" >&2; exit 2; }
echo "Chilpa $variant: $tag at $rev (pinned: $old)"

mkdir -p result
{ echo "REV=${rev:0:12}"; echo "TAG=$tag"; echo "PINNED=$old"; } > "result/$variant.env"

# The scratch copy: the pinned revision in the six places (chilpa-api and the five
# [patch.crates-io] lines) moves, the lock stays as it is and cargo updates what it must.
scratch=$(mktemp -d)
git ls-files -z | xargs -0 cp --parents -t "$scratch"
sed -i -E "s/rev = \"${old}\"/rev = \"${rev}\"/g" "$scratch/Cargo.toml"
grep -c "rev = \"${rev}\"" "$scratch/Cargo.toml" | sed 's/^/rev lines moved: /'

status=pass
if [ "${FORCE_FAIL:-false}" = true ]; then
  echo "forced failure (test of this workflow)" | tee "result/$variant.log"
  status=fail
else
  # No --locked: the pin moved, so the lock has to move with it.
  if ! (cd "$scratch" && cargo test 2>&1) | tee "result/$variant.full.txt"; then status=fail; fi
  # The part that explains the failure: the errors, then the end of the output.
  { grep -E -A6 '^(error|failures:|---- )' "result/$variant.full.txt" | head -n 60; echo '...'; tail -n 25 "result/$variant.full.txt"; } > "result/$variant.log" || true
fi
echo "STATUS=$status" >> "result/$variant.env"
echo "## Chilpa $variant ($tag, ${rev:0:12}): $status" >> "${GITHUB_STEP_SUMMARY:-/dev/null}"
# The job result is the report job's input, not this job's verdict.
exit 0
