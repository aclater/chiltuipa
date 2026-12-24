#!/bin/sh
# In the Ubuntu 24.04 container: the program and the deb.
set -eu
cd /src
export RUSTFLAGS="--remap-path-prefix=/src=. --remap-path-prefix=/cargo=/cargo"
cargo build --release --locked -p chilpa-tui -j "$JOBS"
root=/tmp/deb; rm -rf $root /tmp/shl; mkdir -p $root/usr/bin $root/usr/share/doc/chilpa-tui $root/DEBIAN /tmp/shl/debian
install -m755 /target/release/chilpa-tui $root/usr/bin/chilpa-tui
strip --strip-unneeded $root/usr/bin/chilpa-tui
d=$root/usr/share/doc/chilpa-tui
cp /repo/README.md /out/licenses/THIRD-PARTY-LICENSES.txt $d/
cp /out/licenses/LICENSE $d/LICENSE
cp /out/licenses/LICENSE.chilpa $d/LICENSE.chilpa
cat > $d/copyright <<'EOT'
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: chilpa-tui
Source: https://github.com/aclater/chilpa-tui

Files: *
Copyright: 2026 vicrodh (the licence text of the Chilpa project, which this program is built on)
License: MIT
 The text is in /usr/share/doc/chilpa-tui/LICENSE (this program) and
 /usr/share/doc/chilpa-tui/LICENSE.chilpa (Chilpa's own).
 The licences of the Rust crates linked into the program are in
 /usr/share/doc/chilpa-tui/THIRD-PARTY-LICENSES.txt.
EOT
cd /tmp/shl
printf 'Source: chilpa-tui\n\nPackage: chilpa-tui\nArchitecture: any\n' > debian/control
dpkg-shlibdeps -O -e$root/usr/bin/chilpa-tui > /tmp/shlibs.out
deps=$(sed 's/^shlibs:Depends=//' /tmp/shlibs.out)
echo "Depends: $deps"
size=$(du -sk --exclude=DEBIAN $root | cut -f1)
cat > $root/DEBIAN/control <<EOT
Package: chilpa-tui
Version: 0.1.0-1
Architecture: amd64
Maintainer: aclater <105859+aclater@users.noreply.github.com>
Section: sound
Priority: optional
Installed-Size: $size
Depends: $deps
Homepage: https://github.com/aclater/chilpa-tui
Description: unofficial terminal frontend for Chilpa (unfinished prototype)
 An unofficial, unfinished prototype of a terminal frontend for the Chilpa
 music player, written with AI agents. It is not made or endorsed by the
 Chilpa project. It has its own program name, chilpa-tui, and shares no
 file with the Chilpa packages.
EOT
find $root -type d -exec chmod 755 {} +
dpkg-deb --root-owner-group -Zxz --build $root /out/chilpa-tui_0.1.0-1_amd64.deb
dpkg-deb -I /out/chilpa-tui_0.1.0-1_amd64.deb
lintian /out/chilpa-tui_0.1.0-1_amd64.deb || true
