#!/bin/sh
# In the Ubuntu 24.04 container: the program and the deb.
set -eu
cd /src
export RUSTFLAGS="--remap-path-prefix=/src=. --remap-path-prefix=/cargo=/cargo"
cargo build --release --locked -p chiltuipa -j "$JOBS"
root=/tmp/deb; rm -rf $root /tmp/shl; mkdir -p $root/usr/bin $root/usr/share/doc/chiltuipa $root/DEBIAN /tmp/shl/debian
install -m755 /target/release/chiltuipa $root/usr/bin/chiltuipa
strip --strip-unneeded $root/usr/bin/chiltuipa
d=$root/usr/share/doc/chiltuipa
cp /repo/README.md /out/licenses/THIRD-PARTY-LICENSES.txt $d/
cp /out/licenses/LICENSE $d/LICENSE
cp /out/licenses/LICENSE.chilpa $d/LICENSE.chilpa
cat > $d/copyright <<'EOT'
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: chiltuipa
Source: https://github.com/aclater/chiltuipa

Files: *
Copyright: 2026 vicrodh (the licence text of the Chilpa project, which this program is built on)
License: MIT
 The text is in /usr/share/doc/chiltuipa/LICENSE (this program) and
 /usr/share/doc/chiltuipa/LICENSE.chilpa (Chilpa's own).
 The licences of the Rust crates linked into the program are in
 /usr/share/doc/chiltuipa/THIRD-PARTY-LICENSES.txt.
EOT
cd /tmp/shl
printf 'Source: chiltuipa\n\nPackage: chiltuipa\nArchitecture: any\n' > debian/control
dpkg-shlibdeps -O -e$root/usr/bin/chiltuipa > /tmp/shlibs.out
deps=$(sed 's/^shlibs:Depends=//' /tmp/shlibs.out)
echo "Depends: $deps"
size=$(du -sk --exclude=DEBIAN $root | cut -f1)
cat > $root/DEBIAN/control <<EOT
Package: chiltuipa
Version: 0.1.0-2
Architecture: amd64
Maintainer: aclater <105859+aclater@users.noreply.github.com>
Section: sound
Priority: optional
Installed-Size: $size
Depends: $deps
Replaces: chilpa-tui
Conflicts: chilpa-tui
Provides: chilpa-tui
Homepage: https://github.com/aclater/chiltuipa
Description: unofficial terminal frontend for Chilpa (unfinished prototype)
 An unofficial, unfinished prototype of a terminal frontend for the Chilpa
 music player, written with AI agents. It is not made or endorsed by the
 Chilpa project. It has its own program name, chiltuipa, and shares no
 file with the Chilpa packages.
EOT
find $root -type d -exec chmod 755 {} +
dpkg-deb --root-owner-group -Zxz --build $root /out/chiltuipa_0.1.0-2_amd64.deb
dpkg-deb -I /out/chiltuipa_0.1.0-2_amd64.deb
lintian /out/chiltuipa_0.1.0-2_amd64.deb || true

# The plain archive, built on the same old glibc.
t=chiltuipa-0.1.0-x86_64-linux
rm -rf /tmp/$t; mkdir -p /tmp/$t/licenses
install -m755 $root/usr/bin/chiltuipa /tmp/$t/chiltuipa
cp /repo/README.md /tmp/$t/
cp /out/licenses/LICENSE /out/licenses/LICENSE.chilpa /out/licenses/THIRD-PARTY-LICENSES.txt /tmp/$t/licenses/
tar -C /tmp --owner=0 --group=0 -czf /out/$t.tar.gz $t
objdump -T /tmp/$t/chiltuipa | grep -o 'GLIBC_[0-9.]*' | sort -uV | tail -1 | sed 's/^/oldest glibc that runs it: /'
readelf -d /tmp/$t/chiltuipa | grep NEEDED
