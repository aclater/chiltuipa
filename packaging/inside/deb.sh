#!/bin/sh
# In the Ubuntu 24.04 container: the deb and the plain archive, from the program built by old.sh (glibc 2.34).
set -eu
. /packaging/version.sh
root=/tmp/deb; rm -rf $root /tmp/shl; mkdir -p $root/usr/bin $root/usr/share/doc/chiltuipa $root/DEBIAN /tmp/shl/debian
install -m755 /out/old/chiltuipa $root/usr/bin/chiltuipa
# The program prints its manual page and completions itself. Through files and not a pipe, so a program that fails stops the build.
$root/usr/bin/chiltuipa --man > /tmp/shl/chiltuipa.1
for sh in bash zsh fish; do $root/usr/bin/chiltuipa --completion $sh > /tmp/shl/chiltuipa.$sh; done
gzip -9n /tmp/shl/chiltuipa.1
install -Dm644 /tmp/shl/chiltuipa.1.gz $root/usr/share/man/man1/chiltuipa.1.gz
install -Dm644 /tmp/shl/chiltuipa.bash $root/usr/share/bash-completion/completions/chiltuipa
install -Dm644 /tmp/shl/chiltuipa.zsh $root/usr/share/zsh/vendor-completions/_chiltuipa
install -Dm644 /tmp/shl/chiltuipa.fish $root/usr/share/fish/vendor_completions.d/chiltuipa.fish
for s in 16 32 48 64 128 256; do install -Dm644 /packaging/desktop/icons/$s.png $root/usr/share/icons/hicolor/${s}x${s}/apps/io.github.chiltuipa.Chiltuipa.png; done
install -Dm644 /packaging/desktop/io.github.chiltuipa.Chiltuipa.svg $root/usr/share/icons/hicolor/scalable/apps/io.github.chiltuipa.Chiltuipa.svg
install -Dm644 /packaging/desktop/io.github.chiltuipa.Chiltuipa.desktop $root/usr/share/applications/io.github.chiltuipa.Chiltuipa.desktop
d=$root/usr/share/doc/chiltuipa
cp /repo/README.md /out/licenses/THIRD-PARTY-LICENSES.txt $d/
cp /out/licenses/LICENSE $d/LICENSE
cp /out/licenses/LICENSE.chilpa $d/LICENSE.chilpa
cat > $d/copyright <<'EOT'
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: chiltuipa
Source: https://github.com/chiltuipa/chiltuipa

Files: *
Copyright: 2026 vicrodh (the licence text of the Chilpa project, which this program is built on)
License: MIT
 The text is in /usr/share/doc/chiltuipa/LICENSE (this program) and
 /usr/share/doc/chiltuipa/LICENSE.chilpa (Chilpa's own).
 The licences of the Rust crates linked into the program are in
 /usr/share/doc/chiltuipa/THIRD-PARTY-LICENSES.txt.
EOT
cd /tmp/shl
# Written by hand, not by dpkg-shlibdeps: the program is built on another system, and the names differ between
# releases (the t64 libraries of Debian 13 and Ubuntu 24.04, the plain names before). Each is an alternative.
deps="libc6 (>= 2.34), libasound2t64 | libasound2, libdbus-1-3, libpipewire-0.3-0t64 | libpipewire-0.3-0 (>= 0.3.50), libpulse0, libsqlite3-0 (>= 3.38), libssl3t64 | libssl3, libgcc-s1"
echo "Depends: $deps"
size=$(du -sk --exclude=DEBIAN $root | cut -f1)
cat > $root/DEBIAN/control <<EOT
Package: chiltuipa
Version: $DEB_VERSION
Architecture: amd64
Maintainer: aclater <105859+aclater@users.noreply.github.com>
Section: sound
Priority: optional
Installed-Size: $size
Depends: $deps
Replaces: chilpa-tui
Conflicts: chilpa-tui
Provides: chilpa-tui
Homepage: https://github.com/chiltuipa/chiltuipa
Description: terminal interface for the Chilpa music player
 Chilpa in a terminal: library, search, queue and playback.
 An independent project, not part of Chilpa. It has its own program name, chiltuipa, and shares no
 file with the Chilpa packages.
EOT
find $root -type d -exec chmod 755 {} +
dpkg-deb --root-owner-group -Zxz --build $root "/out/$DEB_FILE"
dpkg-deb -I "/out/$DEB_FILE"
lintian "/out/$DEB_FILE" || true

# The plain archive, built on the same old glibc.
t=${TAR_FILE%.tar.gz}
rm -rf /tmp/$t; mkdir -p /tmp/$t/licenses
install -m755 $root/usr/bin/chiltuipa /tmp/$t/chiltuipa
cp /repo/README.md /tmp/$t/
# The files a package puts under /usr/share (manual page, completions, menu entry, icons, appstream data): the AUR package copies them.
mkdir -p /tmp/$t/share
cp -a $root/usr/share/man $root/usr/share/bash-completion $root/usr/share/zsh $root/usr/share/fish $root/usr/share/icons $root/usr/share/applications /tmp/$t/share/
mkdir -p /tmp/$t/share/metainfo; cp /packaging/flatpak/io.github.chiltuipa.Chiltuipa.metainfo.xml /tmp/$t/share/metainfo/
sed -i "s|<release version=\"[^\"]*\"|<release version=\"$PKG_VERSION\"|" /tmp/$t/share/metainfo/io.github.chiltuipa.Chiltuipa.metainfo.xml
cp /out/licenses/LICENSE /out/licenses/LICENSE.chilpa /out/licenses/THIRD-PARTY-LICENSES.txt /tmp/$t/licenses/
tar -C /tmp --owner=0 --group=0 -czf "/out/$TAR_FILE" $t
objdump -T /tmp/$t/chiltuipa | grep -o 'GLIBC_[0-9.]*' | sort -uV | tail -1 | sed 's/^/oldest glibc that runs it: /'
readelf -d /tmp/$t/chiltuipa | grep NEEDED
