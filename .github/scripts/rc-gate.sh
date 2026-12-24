#!/bin/bash
# The rule for a final tag: it is the same commit as its latest release candidate, except
# the version lines. So what was proved on the candidate is what ships.
#   rc-gate.sh RC_REF FINAL_REF VERSION
# Every added or removed line between the two commits has to contain VERSION (for example
# 0.1.1), "-rc", "Unreleased" or a date (the changelog heading), or be blank. Anything else
# is code, packaging or text that was not proved, and stops the release (exit 1).
set -euo pipefail
rc=${1:?release candidate ref}; final=${2:?final ref}; version=${3:?version}
bad=$(git diff -U0 --no-color "$rc" "$final" \
    | grep -E '^[+-]' | grep -vE '^(\+\+\+|---) ' \
    | grep -vE '^[+-][[:space:]]*$' \
    | grep -vF -e "$version" -e "-rc" -e "Unreleased" \
    | grep -vE '[0-9]{4}-[0-9]{2}-[0-9]{2}' || true)
if [ -n "$bad" ]; then
    echo "The final tag differs from the release candidate $rc in more than the version lines:"
    echo "$bad"
    echo "Files: $(git diff --name-only "$rc" "$final" | tr '\n' ' ')"
    exit 1
fi
echo "$final differs from $rc in version lines only ($(git diff --name-only "$rc" "$final" | tr '\n' ' '))"
