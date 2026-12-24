#!/bin/sh
# In the builder: the program and the rpm.
set -eu
. /packaging/version.sh
cd /src
export RUSTFLAGS="--remap-path-prefix=/src=. --remap-path-prefix=/cargo=/cargo"
cargo build --release --locked -p chiltuipa -j "$JOBS"
stage=/tmp/stage
rm -rf $stage /tmp/rpmbuild; mkdir -p $stage
cp /target/release/chiltuipa $stage/
cp /out/licenses/LICENSE /out/licenses/LICENSE.chilpa /out/licenses/THIRD-PARTY-LICENSES.txt $stage/
cp /repo/README.md $stage/
rpmbuild -bb --with prebuilt --define "_topdir /tmp/rpmbuild" --define "_sourcedir $stage" --define "dist %{nil}" --define "pkg_version $RPM_VERSION" --define "pkg_release $RELEASE" \
  --define "crate_licenses $(cat /out/licenses/expression.txt)" /packaging/rpm/chiltuipa.spec
cp "/tmp/rpmbuild/RPMS/x86_64/chiltuipa-$RPM_VERSION-$RELEASE.x86_64.rpm" "/out/$RPM_FILE"
rpm -qp --requires "/out/$RPM_FILE"
rpmlint "/out/$RPM_FILE" || true
