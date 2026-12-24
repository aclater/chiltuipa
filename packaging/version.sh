#!/bin/sh
# Names and versions of the packages, read by the scripts in inside/ and proof/.
# The defaults are the version of the last demo package. A build that is not
# a release sets SNAPSHOT (for example 20261224.17.g1a2b3c4) and the versions
# become 0.1.0^SNAPSHOT (rpm) and 0.1.0+gitSNAPSHOT-RELEASE (deb). Both sort
# after 0.1.0-2 and before 0.1.1: "^" and "+" add to the version they follow.
VERSION=${VERSION:-0.1.0}
RELEASE=${RELEASE:-2}
SNAPSHOT=${SNAPSHOT:-}
if [ -n "$SNAPSHOT" ]; then
  RPM_VERSION="$VERSION^$SNAPSHOT"
  DEB_VERSION="$VERSION+git$SNAPSHOT-$RELEASE"
  FILE_VERSION="$VERSION.$SNAPSHOT"
else
  RPM_VERSION=$VERSION
  DEB_VERSION="$VERSION-$RELEASE"
  FILE_VERSION=$VERSION
fi
RPM_FILE=${RPM_FILE:-chiltuipa-$RPM_VERSION-$RELEASE.x86_64.rpm}
DEB_FILE=${DEB_FILE:-chiltuipa_${DEB_VERSION}_amd64.deb}
TAR_FILE=${TAR_FILE:-chiltuipa-$FILE_VERSION-x86_64-linux.tar.gz}
FLATPAK_FILE=${FLATPAK_FILE:-io.github.aclater.Chiltuipa-$FILE_VERSION.x86_64.flatpak}
