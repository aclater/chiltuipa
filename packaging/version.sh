#!/bin/sh
# The ONE place that makes the version of a build. Read ("." this file) by .copr/srpm.sh, build.sh
# and the proof scripts (the preview and release workflows will read it too).
#
# Before the first full release every build is 0.1.N, where N is the number of commits of the history of
# the commit that is built (git rev-list --count HEAD): it rises with every change on main, and the
# same commit has the same version everywhere (the COPR rpm, the release page, the preview).
#
# Release tags change the base:
#   tag v0.2.0-rcN on the commit   0.2.0~rcN  (the tilde sorts below 0.2.0 and above every 0.1.N, in rpm and dpkg)
#   tag v0.2.0 on the commit       0.2.0
#   later builds of main           0.2.N, N the number of commits since the newest final tag v0.M.0 (0.2.1, 0.2.2, ...)
# The tag must be an ancestor of main (squash-merged release branches never are). Tags with M below 2, a candidate
# after its final (same or later minor merged), are not release tags: the first is ignored, the second refused.
# The same rule holds for a later v0.3.0: the newest final tag v0.M.0 reachable from the commit is the base.
# No date and no commit are in the version; the commit is shown by "chiltuipa --version" and kept in
# the package text. The rpm and the deb are VERSION-1.
#
# Run from the repository with its whole history and its tags. Inside the build containers (no git
# there) the values come from the environment (PKG_VERSION, PKG_COMMIT), which build.sh sets.
if [ -z "${PKG_VERSION:-}" ]; then
  if [ "$(git rev-parse --is-shallow-repository)" = true ]; then
    echo "version.sh: the clone is shallow, the commit count would be wrong" >&2
    return 1 2>/dev/null || exit 1
  fi
  # Release tags are v0.M.0 and v0.M.0-rcN with M of 2 or more (0.1.N is the number scheme of the demos,
  # so v0.1.0 must never count as a release).
  _m='([2-9]|[1-9][0-9]+)'
  _rc=$(git tag --points-at HEAD | grep -E "^v0\\.$_m\\.0-rc[1-9][0-9]*\$" | sort -V | tail -n 1 || true)
  _final=$(git tag --points-at HEAD | grep -E "^v0\\.$_m\\.0\$" | sort -V | tail -n 1 || true)
  _merged=$(git tag --merged HEAD | grep -E "^v0\\.$_m\\.0\$" | sort -V | tail -n 1 || true)
  if [ -n "$_final" ]; then
    PKG_VERSION=${_final#v}
  elif [ -n "$_rc" ]; then
    # A candidate made after a final tag of the same or a later minor is below a published version: refuse.
    _rcminor=${_rc#v0.}; _rcminor=${_rcminor%%.*}
    _mergedminor=${_merged#v0.}; _mergedminor=${_mergedminor%%.*}
    if [ -n "$_merged" ] && [ "$_mergedminor" -ge "$_rcminor" ]; then
      echo "version.sh: the tag $_rc is on a commit that already contains $_merged: a candidate after its final is below a published version" >&2
      return 1 2>/dev/null || exit 1
    fi
    PKG_VERSION=${_rc#v}
    PKG_VERSION=${PKG_VERSION%-rc*}~rc${_rc##*-rc}
  elif [ -n "$_merged" ]; then
    PKG_VERSION=${_merged#v}
    PKG_VERSION=${PKG_VERSION%.0}.$(git rev-list --count "$_merged..HEAD")
  else
    PKG_VERSION=0.1.$(git rev-list --count HEAD)
  fi
  unset _m _rc _final _merged _rcminor _mergedminor
  PKG_COMMIT=$(git rev-parse --short=8 HEAD)
fi
# File names: GitHub may rewrite a tilde in an asset name, so the files say -rcN, the package version keeps the tilde.
FILE_VERSION=$(printf '%s' "$PKG_VERSION" | sed 's/~/-/')
RELEASE=${RELEASE:-1}
RPM_VERSION=$PKG_VERSION
DEB_VERSION="$PKG_VERSION-$RELEASE"
# The machine the files are for, as rpm names it (PKG_ARCH, else this one); the deb has its own name for it.
PKG_ARCH=${PKG_ARCH:-$(uname -m)}
case $PKG_ARCH in x86_64) DEB_ARCH=amd64;; aarch64) DEB_ARCH=arm64;; *) DEB_ARCH=$PKG_ARCH;; esac
RPM_FILE=${RPM_FILE:-chiltuipa-$FILE_VERSION-$RELEASE.$PKG_ARCH.rpm}
DEB_FILE=${DEB_FILE:-chiltuipa_${FILE_VERSION}-${RELEASE}_$DEB_ARCH.deb}
TAR_FILE=${TAR_FILE:-chiltuipa-$FILE_VERSION-$PKG_ARCH-linux.tar.gz}
FLATPAK_FILE=${FLATPAK_FILE:-io.github.chiltuipa.Chiltuipa-$FILE_VERSION.$PKG_ARCH.flatpak}
export PKG_VERSION PKG_COMMIT PKG_ARCH DEB_ARCH RELEASE RPM_FILE DEB_FILE TAR_FILE FLATPAK_FILE
