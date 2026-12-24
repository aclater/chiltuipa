#!/bin/sh
# The ONE place that makes the version of a build. Read ("." this file) by .copr/srpm.sh, build.sh
# and the proof scripts (the preview and release workflows will read it too).
#
# Every build is 0.1.N, where N is the number of commits of the history of the commit that is built
# (git rev-list --count HEAD): it rises with every change on main, and the same commit has the same
# version everywhere (the COPR rpm, the release page, the preview). No date and no commit are in the
# version; the commit is shown by "chiltuipa --version" and kept in the package text. The rpm and
# the deb are 0.1.N-1. A release is the build of the commit that is tagged v0.1.N. To start 0.2, change
# BASE: the next real version is 0.2.N and sorts above every 0.1.N.
#
# Run from the repository with its whole history. Inside the build containers (no git there) the
# values come from the environment (PKG_VERSION, PKG_COMMIT), which build.sh sets.
BASE=0.1
if [ -z "${PKG_VERSION:-}" ]; then
  if [ "$(git rev-parse --is-shallow-repository)" = true ]; then
    echo "version.sh: the clone is shallow, the commit count would be wrong" >&2
    return 1 2>/dev/null || exit 1
  fi
  PKG_VERSION=$BASE.$(git rev-list --count HEAD)
  PKG_COMMIT=$(git rev-parse --short=8 HEAD)
fi
RELEASE=${RELEASE:-1}
RPM_VERSION=$PKG_VERSION
DEB_VERSION="$PKG_VERSION-$RELEASE"
RPM_FILE=${RPM_FILE:-chiltuipa-$RPM_VERSION-$RELEASE.x86_64.rpm}
DEB_FILE=${DEB_FILE:-chiltuipa_${DEB_VERSION}_amd64.deb}
TAR_FILE=${TAR_FILE:-chiltuipa-$PKG_VERSION-x86_64-linux.tar.gz}
FLATPAK_FILE=${FLATPAK_FILE:-io.github.chiltuipa.Chiltuipa-$PKG_VERSION.x86_64.flatpak}
export PKG_VERSION PKG_COMMIT RELEASE RPM_FILE DEB_FILE TAR_FILE FLATPAK_FILE
