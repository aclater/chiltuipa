#!/bin/sh
# Makes the source rpm of the commit checked out in the current folder.
#   .copr/srpm.sh OUTDIR SPEC
# The version is made from the history, see .copr/Makefile.
set -eu
outdir=$1
spec=$2
# The commit count and the last tag need the whole history; COPR clones 500 commits deep.
if [ "$(git rev-parse --is-shallow-repository)" = true ]; then
    git fetch --quiet --unshallow --tags
fi
if [ "$(git rev-parse --is-shallow-repository)" = true ]; then
    echo "the clone is still shallow: the commit count would be wrong" >&2
    exit 1
fi
sha=$(git rev-parse --short=8 HEAD)
# The version of the demo package; the base of every build while there is no release tag.
demo=0.1.0
last=$(git tag --merged HEAD | grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' | sort -V | tail -n 1 || true)
tag=$(git tag --points-at HEAD | grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' | sort -V | tail -n 1 || true)
if [ -n "$tag" ]; then
    # A release: the tag names the version, and nothing is added to it.
    version=${tag#v}
    higher=$(printf '%s\n%s\n' "$demo" "$version" | sort -V | tail -n 1)
    if [ "$version" = "$demo" ] || [ "$higher" != "$version" ]; then
        echo "the tag $tag is not above the demo package $demo-2 that users have installed" >&2
        exit 1
    fi
    cargo=$(sed -n 's/^version = "\(.*\)"$/\1/p' chiltuipa/Cargo.toml | head -n 1)
    if [ "$cargo" != "$version" ]; then
        echo "the tag $tag does not match the version $cargo in chiltuipa/Cargo.toml" >&2
        exit 1
    fi
else
    base=${last:+${last#v}}
    base=${base:-$demo}
    day=$(TZ=UTC git log -1 --format=%cd --date=format-local:%Y%m%d HEAD)
    count=$(git rev-list --count HEAD)
    version="$base^$day.$count.g$sha"
fi
release=1
commit=$sha
top=$(mktemp -d)
mkdir -p "$top/SOURCES" "$top/SPECS" "$outdir"
git archive --format=tar.gz --prefix="chiltuipa-$commit/" -o "$top/SOURCES/chiltuipa-$commit.tar.gz" HEAD
{ printf '%%global pkg_version %s\n%%global pkg_release %s\n%%global commit %s\n' "$version" "$release" "$commit"; cat "$spec"; } > "$top/SPECS/chiltuipa.spec"
rpmbuild -bs --define "_topdir $top" --define "_srcrpmdir $outdir" "$top/SPECS/chiltuipa.spec"
rm -rf "$top"
