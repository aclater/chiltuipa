#!/bin/sh
# Makes the source rpm of the commit checked out in the current folder.
#   .copr/srpm.sh OUTDIR SPEC
set -eu
outdir=$1
spec=$2
sha=$(git rev-parse --short=8 HEAD)
base=$(sed -n 's/^version = "\(.*\)"$/\1/p' chiltuipa/Cargo.toml | head -n 1)
tag=$(git describe --exact-match --tags --match 'v[0-9]*' HEAD 2>/dev/null || true)
case "$tag" in
    v[0-9]*.[0-9]*.[0-9]*)
        # A release: the tag names the version, and nothing is added to it.
        version=${tag#v}; release=1; commit=$sha ;;
    *)
        day=$(TZ=UTC git log -1 --format=%cd --date=format:%Y%m%d HEAD)
        count=$(git rev-list --count HEAD)
        version="$base^$day.$count.g$sha"; release=1; commit=$sha ;;
esac
top=$(mktemp -d)
mkdir -p "$top/SOURCES" "$top/SPECS" "$outdir"
git archive --format=tar.gz --prefix="chiltuipa-$commit/" -o "$top/SOURCES/chiltuipa-$commit.tar.gz" HEAD
{ printf '%%global pkg_version %s\n%%global pkg_release %s\n%%global commit %s\n' "$version" "$release" "$commit"; cat "$spec"; } > "$top/SPECS/chiltuipa.spec"
rpmbuild -bs --define "_topdir $top" --define "_srcrpmdir $outdir" "$top/SPECS/chiltuipa.spec"
rm -rf "$top"
