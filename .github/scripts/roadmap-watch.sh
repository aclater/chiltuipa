#!/bin/bash
# Reads, read-only, the state of two entries of Chilpa's docs/roadmap.md ("A control API,
# with its documentation" and "Hive mode") and of the docs/ pages about them, from a
# clone of Chilpa's main without file contents. Writes result/roadmap.state.
# A missing roadmap file and removed entries are different states and read differently.
set -euo pipefail

url=$(grep -m1 -oE 'https://github.com/[^"]+/chilpa' Cargo.toml)
work=$(mktemp -d)
git clone --quiet --no-checkout --filter=blob:none "$url" "$work/chilpa"
mkdir -p result
{
  echo "roadmap lines:"
  if roadmap=$(git -C "$work/chilpa" show HEAD:docs/roadmap.md 2>/dev/null); then
    printf '%s\n' "$roadmap" | grep -iE 'control api|hive mode' || echo "(docs/roadmap.md exists, no such entry)"
  else
    echo "(docs/roadmap.md does not exist)"
  fi
  echo "docs pages:"
  git -C "$work/chilpa" ls-tree -r --name-only HEAD docs | grep -iE 'control|hive' | sort || echo "(none)"
} > result/roadmap.state
cat result/roadmap.state
