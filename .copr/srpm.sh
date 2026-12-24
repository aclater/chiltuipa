#!/bin/sh
# Makes the source rpm of the commit checked out in the current folder.
#   .copr/srpm.sh OUTDIR SPEC
# The version is made by packaging/version.sh, the one place that makes it (0.1.N, 0.M.0~rcN, 0.M.0, 0.M.N).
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
# The values come from the history of this clone, never from the environment.
unset PKG_VERSION PKG_COMMIT RELEASE
. packaging/version.sh
printf '%s\n' "$PKG_VERSION" | grep -Eq '^0\.[0-9]+\.[0-9]+(~rc[0-9]+)?$' || { echo "the version $PKG_VERSION is not 0.M.N or 0.M.0~rcN" >&2; exit 1; }
# A demo tag v0.1.N must name the commit count of the tagged commit, so that the COPR rpm and
# the release page have the same version.
for tag in $(git tag --points-at HEAD | grep -E '^v0\.1\.[0-9]+$' || true); do
    [ "${tag#v}" = "$PKG_VERSION" ] || { echo "the tag $tag is not v$PKG_VERSION, the commit count of this commit" >&2; exit 1; }
done
version=$PKG_VERSION
commit=$PKG_COMMIT
top=$(mktemp -d)
mkdir -p "$top/SOURCES" "$top/SPECS" "$outdir"
git archive --format=tar.gz --prefix="chiltuipa-$commit/" -o "$top/SOURCES/chiltuipa-$commit.tar.gz" HEAD
{ printf '%%global pkg_version %s\n%%global pkg_release %s\n%%global commit %s\n' "$version" "$RELEASE" "$commit"; cat "$spec"; } > "$top/SPECS/chiltuipa.spec"
rpmbuild -bs --define "_topdir $top" --define "_srcrpmdir $outdir" "$top/SPECS/chiltuipa.spec"
rm -rf "$top"
