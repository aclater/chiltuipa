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
  _rc=$(git tag --points-at HEAD | grep -E '^v0\.[0-9]+\.0-rc[0-9]+$' | sort -V | tail -n 1 || true)
  _final=$(git tag --points-at HEAD | grep -E '^v0\.[0-9]+\.0$' | sort -V | tail -n 1 || true)
  if [ -n "$_final" ]; then
    PKG_VERSION=${_final#v}
  elif [ -n "$_rc" ]; then
    PKG_VERSION=${_rc#v}
    PKG_VERSION=${PKG_VERSION%-rc*}~rc${_rc##*-rc}
  else
    _base=$(git tag --merged HEAD | grep -E '^v0\.[0-9]+\.0$' | sort -V | tail -n 1 || true)
    if [ -n "$_base" ]; then
      PKG_VERSION=${_base#v}
      PKG_VERSION=${PKG_VERSION%.0}.$(git rev-list --count "$_base..HEAD")
    else
      PKG_VERSION=0.1.$(git rev-list --count HEAD)
    fi
  fi
  unset _rc _final _base
  PKG_COMMIT=$(git rev-parse --short=8 HEAD)
fi
RELEASE=${RELEASE:-1}
RPM_VERSION=$PKG_VERSION
DEB_VERSION="$PKG_VERSION-$RELEASE"
RPM_FILE=${RPM_FILE:-chiltuipa-$RPM_VERSION-$RELEASE.x86_64.rpm}
DEB_FILE=${DEB_FILE:-chiltuipa_${DEB_VERSION}_amd64.deb}
TAR_FILE=${TAR_FILE:-chiltuipa-$PKG_VERSION-x86_64-linux.tar.gz}
FLATPAK_FILE=${FLATPAK_FILE:-io.github.aclater.Chiltuipa-$PKG_VERSION.x86_64.flatpak}
export PKG_VERSION PKG_COMMIT RELEASE RPM_FILE DEB_FILE TAR_FILE FLATPAK_FILE
