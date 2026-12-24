#!/bin/bash
# Keeps docs/roadmap.md in step with the code. A roadmap line is "- [ ] text (#n, ...)"; a
# ticked line "- [x] text (since 0.1.1)" is in a release.
#
#   roadmap-check.sh pr      --roadmap FILE --text FILE
#       Every issue that the text (the pull request body and its commit messages) closes with
#       "Closes #n", "Fixes #n" or "Resolves #n", and that is on a roadmap line, must have that
#       line ticked.
#   roadmap-check.sh release --roadmap FILE --issues FILE --subjects FILE [--old FILE --version V]
#       For a release: a closed issue on a roadmap line needs the line ticked; a ticked line
#       needs all its issues closed; an issue named in a "feat(...)" subject since the last release
#       needs a roadmap line; with --old (the roadmap of the last release) and --version, a line
#       ticked since then must say "since V".
#   roadmap-check.sh notes   --roadmap FILE --old FILE
#       Prints the lines ticked since the old roadmap, without the tick and the "since" text.
#
# Both modes also require "since <version>" on every ticked line. FILE of --issues has one line
# per issue, "NUMBER open" or "NUMBER closed" (gh issue list --state all). FILE of --subjects has
# one commit subject per line. Exit 0 when all is well; otherwise the lines that break a rule are
# printed and the exit is 1. Needs no network.
set -euo pipefail

mode=${1:?pr, release or notes}; shift
roadmap=""; text=""; issues=""; subjects=""; old=""; version=""
while [ $# -gt 0 ]; do
    case $1 in
        --roadmap) roadmap=$2 ;; --text) text=$2 ;; --issues) issues=$2 ;;
        --subjects) subjects=$2 ;; --old) old=$2 ;; --version) version=$2 ;;
        *) echo "unknown option $1" >&2; exit 2 ;;
    esac
    shift 2
done
[ -f "$roadmap" ] || { echo "no roadmap file: $roadmap" >&2; exit 2; }

failed=0
bad() { echo "roadmap: $*"; failed=1; }
lines() { grep -E '^- \[[ x]\] ' "$1" || true; }                # the checklist lines
numbers() { grep -oE '#[0-9]+' <<< "$1" | tr -d '#' | sort -un || true; }
ticked() { [[ $1 == "- [x] "* ]]; }
plain() { sed -E 's/^- \[[ x]\] //; s/ ?\(since [^)]*\)//' <<< "$1"; }   # the line without tick and since

# A ticked line says since which version, in round brackets.
while IFS= read -r line; do
    [ -n "$line" ] || continue
    if ticked "$line" && ! grep -qE '\(since [0-9][^)]*\)' <<< "$line"; then
        bad "ticked, but no \"(since <version>)\": $line"
    fi
done <<< "$(lines "$roadmap")"

state_of() { awk -v n="$1" '$1 == n { print $2 }' "$issues"; }

case $mode in
pr)
    [ -f "$text" ] || { echo "no text file: $text" >&2; exit 2; }
    # "Closes #n" and the other keywords GitHub knows, in any case, also "Closes: #n".
    closed=$(grep -ioE '(close[sd]?|fix(e[sd])?|resolve[sd]?):? +#[0-9]+' "$text" | grep -oE '[0-9]+$' | sort -un || true)
    for n in $closed; do
        while IFS= read -r line; do
            [ -n "$line" ] || continue
            if ! ticked "$line" && grep -qxF "$n" <<< "$(numbers "$line")"; then
                bad "this change closes #$n, so its roadmap line must be ticked in the same change: $line"
            fi
        done <<< "$(lines "$roadmap")"
    done
    ;;
release)
    [ -f "$issues" ] && [ -f "$subjects" ] || { echo "release needs --issues and --subjects" >&2; exit 2; }
    all=""
    while IFS= read -r line; do
        [ -n "$line" ] || continue
        for n in $(numbers "$line"); do
            all="$all $n"
            s=$(state_of "$n")
            [ -n "$s" ] || continue                       # not an issue (a label link, a pull request)
            if ticked "$line"; then
                [ "$s" = closed ] || bad "ticked, but #$n is $s: $line"
            else
                [ "$s" != closed ] || bad "#$n is closed, so the line must be ticked: $line"
            fi
        done
    done <<< "$(lines "$roadmap")"
    # A feature merged since the last release needs a line. Only numbers that are issues count:
    # a squash merge names its pull request in the subject.
    while IFS= read -r subject; do
        [[ $subject == feat* ]] || continue
        for n in $(numbers "$subject"); do
            [ -n "$(state_of "$n")" ] || continue
            case " $all " in *" $n "*) ;; *) bad "merged feature of #$n has no roadmap line: $subject" ;; esac
        done
    done < "$subjects"
    if [ -n "$old" ]; then
        : "${version:?--old needs --version}"
        while IFS= read -r line; do
            ticked "$line" || continue
            grep -qF -- "$(plain "$line")" <(lines "$old" | grep '^- \[x\] ' | sed -E 's/^- \[x\] //; s/ ?\(since [^)]*\)//') && continue
            grep -qF "(since $version)" <<< "$line" || bad "ticked since the last release, so it must say \"(since $version)\": $line"
        done <<< "$(lines "$roadmap")"
    fi
    ;;
notes)
    [ -f "$old" ] || { echo "notes needs --old" >&2; exit 2; }
    oldticked=$(lines "$old" | grep '^- \[x\] ' | sed -E 's/^- \[x\] //; s/ ?\(since [^)]*\)//' || true)
    while IFS= read -r line; do
        ticked "$line" || continue
        p=$(plain "$line")
        grep -qxF -- "$p" <<< "$oldticked" || echo "$p"
    done <<< "$(lines "$roadmap")"
    exit 0
    ;;
*) echo "unknown mode $mode" >&2; exit 2 ;;
esac

[ $failed = 0 ] && echo "roadmap: ok"
exit $failed
