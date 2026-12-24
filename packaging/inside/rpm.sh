#!/bin/sh
# In the builder: the program and the rpm.
set -eu
cd /src
export RUSTFLAGS="--remap-path-prefix=/src=. --remap-path-prefix=/cargo=/cargo"
cargo build --release --locked -p chilpa-tui -j "$JOBS"
stage=/tmp/stage
rm -rf $stage /tmp/rpmbuild; mkdir -p $stage
cp /target/release/chilpa-tui $stage/
cp /out/licenses/LICENSE /out/licenses/LICENSE.chilpa /out/licenses/THIRD-PARTY-LICENSES.txt $stage/
cp /repo/README.md $stage/
rpmbuild -bb --define "_topdir /tmp/rpmbuild" --define "_sourcedir $stage" --define "dist %{nil}" \
  --define "crate_licenses $(cat /out/licenses/expression.txt)" /packaging/rpm/chilpa-tui.spec
cp /tmp/rpmbuild/RPMS/x86_64/chilpa-tui-*.rpm /out/
rpm -qp --requires /out/chilpa-tui-0.1.0-1.x86_64.rpm
rpmlint /out/chilpa-tui-0.1.0-1.x86_64.rpm || true
