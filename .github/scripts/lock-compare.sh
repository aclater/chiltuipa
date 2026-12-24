#!/bin/bash
# Compares the package versions of Cargo.lock with the Cargo.lock of Chilpa at the commit
# Cargo.toml pins. We start from Chilpa's lock (docs/dependencies.md), so every difference
# has to be on purpose, and a crate may never be OLDER than what Chilpa tested.
# Chilpa is cloned read-only, without file contents but the one lock file.
# Usage: lock-compare.sh [workdir]. Writes a table to $GITHUB_STEP_SUMMARY when set.
set -euo pipefail
export LC_ALL=C

work=${1:-$(mktemp -d)}
rev=$(grep -m1 -oE 'chilpa", rev = "[0-9a-f]+"' Cargo.toml | grep -oE '[0-9a-f]{7,40}')
url=$(grep -m1 -oE 'https://github.com/[^"]+/chilpa' Cargo.toml)
echo "Chilpa at ${rev}"

git clone --quiet --no-checkout --filter=blob:none "$url" "$work/chilpa"
git -C "$work/chilpa" show "${rev}:Cargo.lock" > "$work/chilpa.lock"

# "name version" per package, one line each, sorted. Only [[package]] tables count (not
# [[patch.unused]] or the metadata). Names and versions from Chilpa's lock are checked
# against the characters crates.io allows before they reach any output.
versions() {
  awk '/^\[/ {inpkg = ($0 == "[[package]]"); n = ""}
       inpkg && /^name = / {gsub(/"/, "", $3); n = $3}
       inpkg && /^version = / && n != "" {gsub(/"/, "", $3); print n, $3; n = ""}' "$1" |
    grep -E '^[A-Za-z0-9_.-]+ [0-9A-Za-z.+-]+$' | sort -u
}
versions Cargo.lock > "$work/ours.txt"
versions "$work/chilpa.lock" > "$work/theirs.txt"

# a < b as versions: the numbers by sort -V, and a pre-release (1.0.0-rc.1) is lower than
# its release (1.0.0), which sort -V gets the other way round.
vlt() {
  local a=$1 b=$2 ac=${1%%-*} bc=${2%%-*}
  if [ "$ac" = "$bc" ]; then
    [ "$a" != "$b" ] && [[ "$a" == *-* ]] && [[ "$b" != *-* ]]
  else
    [ "$(printf '%s\n%s\n' "$ac" "$bc" | sort -V | head -n1)" = "$ac" ]
  fi
}

# Highest version of each crate on each side, per compatible series (0.x for 0.x, the major
# otherwise): Chilpa's lock holds two wasmparser, and only the series we use is comparable.
highest() { sed -E 's/^(\S+) (0\.[0-9]+|[0-9]+)\.([^ ]*)$/\1@\2 \2.\3/' "$1" | sort -k1,1 -k2,2V | awk '{h[$1]=$2} END {for (n in h) print n, h[n]}' | sort; }
highest "$work/ours.txt" > "$work/ours.max"
highest "$work/theirs.txt" > "$work/theirs.max"

join -a1 -a2 -e '-' -o 0,1.2,2.2 "$work/theirs.max" "$work/ours.max" > "$work/joined.txt"  # name chilpa ours

older=0
same=0
only_theirs=0
only_ours=0
table="| crate | Chilpa | ours | |\n|---|---|---|---|\n"
while read -r name chilpa ours; do
  if [ "$chilpa" = "$ours" ]; then same=$((same + 1)); continue; fi
  if [ "$ours" = "-" ]; then only_theirs=$((only_theirs + 1)); continue; fi
  if [ "$chilpa" = "-" ]; then only_ours=$((only_ours + 1)); continue; fi
  if vlt "$ours" "$chilpa"; then note="OLDER than Chilpa"; older=$((older + 1))
  else note="newer"; fi
  table+="| ${name} | ${chilpa} | ${ours} | ${note} |\n"
  if [ "$note" = "OLDER than Chilpa" ]; then echo "::error::${name} is ${ours} in our Cargo.lock, Chilpa tested ${chilpa}"; fi
done < "$work/joined.txt"

# A crate we hold only in a series BELOW every version Chilpa has (0.14 where Chilpa has
# 1.x) is a downgrade the series join cannot see: compare by crate name alone.
sed -E 's/@[^ ]+//' "$work/ours.max" | sort -k1,1 -k2,2V | awk '{h[$1]=$2} END {for (n in h) print n, h[n]}' | sort > "$work/ours.name"
sed -E 's/@[^ ]+//' "$work/theirs.max" | sort -k1,1 -k2,2V | awk '!($1 in l) {l[$1]=$2} END {for (n in l) print n, l[n]}' | sort > "$work/theirs.min"
while read -r name chilpa_min ours_max; do
  if vlt "$ours_max" "$chilpa_min"; then
    older=$((older + 1))
    table+="| ${name} | ${chilpa_min} | ${ours_max} | OLDER than every Chilpa version |\n"
    echo "::error::${name} is ${ours_max} in our Cargo.lock, Chilpa has ${chilpa_min} or later"
  fi
done < <(join -o 0,1.2,2.2 "$work/theirs.min" "$work/ours.name")

{
  echo "## Cargo.lock against Chilpa ${rev}"
  echo
  echo "${same} crates are at the same version; ${only_theirs} are in Chilpa's lock only (its other crates, which we do not build) and ${only_ours} in ours only (chiltuipa's own dependencies). Where both have the crate, these differ (newer is what cargo resolved when we locked; an older one fails this check):"
  echo
  printf '%b' "$table"
} | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"

if [ "$older" -ne 0 ]; then
  echo "::error::${older} crate(s) in our Cargo.lock are older than in Chilpa's"
  exit 1
fi
