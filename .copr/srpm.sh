#!/bin/sh
# Makes the source rpm of the commit checked out in the current folder.
#   .copr/srpm.sh OUTDIR SPEC
# The version is made by packaging/version.sh, the one place that makes it: 0.1.N, N the commit count.
set -eu
outdir=$1
spec=$2
# The commit count needs the whole history; COPR clones 500 commits deep.
if [ "$(git rev-parse --is-shallow-repository)" = true ]; then
    git fetch --quiet --unshallow --tags
fi
if [ "$(git rev-parse --is-shallow-repository)" = true ]; then
    echo "the clone is still shallow: the commit count would be wrong" >&2
    exit 1
fi
. packaging/version.sh
version=$PKG_VERSION
commit=$PKG_COMMIT
top=$(mktemp -d)
mkdir -p "$top/SOURCES" "$top/SPECS" "$outdir"
git archive --format=tar.gz --prefix="chiltuipa-$commit/" -o "$top/SOURCES/chiltuipa-$commit.tar.gz" HEAD
{ printf '%%global pkg_version %s\n%%global pkg_release %s\n%%global commit %s\n' "$version" "$RELEASE" "$commit"; cat "$spec"; } > "$top/SPECS/chiltuipa.spec"
rpmbuild -bs --define "_topdir $top" --define "_srcrpmdir $outdir" "$top/SPECS/chiltuipa.spec"
rm -rf "$top"
