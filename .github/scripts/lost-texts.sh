#!/bin/bash
# lost-texts.sh CHILPA_DIR : the texts (msgid) of Chilpa's own catalogs that are in HEAD but no longer in the working tree.
# Prints each one and exits 1 if there is any; exits 0 otherwise. By the set of texts, not by diff lines: git diff -U0
# pairs a text with its neighbour when ours are inserted before it ("Player" after "Played together") and then shows a
# text that only moved as removed. A catalog that is gone loses every text. Single-line msgids only.
set -u
chilpa=${1:?usage: lost-texts.sh CHILPA_DIR}
lost=$(for f in $(git -C "$chilpa" ls-files crates/chilpa-i18n/translations); do
    comm -23 <(git -C "$chilpa" show "HEAD:$f" | grep -E "^msgid " | sort -u) <( { grep -E "^msgid " "$chilpa/$f" 2>/dev/null || true; } | sort -u)
done)
[ -z "$lost" ] && exit 0
echo "$lost"
exit 1
