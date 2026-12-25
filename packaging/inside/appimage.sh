#!/bin/sh
# In the AlmaLinux 9 container (old.Containerfile): the AppImage, from the program old.sh built (glibc 2.34).
# Needs the network for the two tools (pinned and checked by sha256 in appimage/tools.lock).
set -eu
. /packaging/version.sh
. /packaging/appimage/tools.lock
w=/tmp/ai; rm -rf $w; mkdir -p $w/tools $w/AppDir
get() { curl -fsSL -o "$2" "$1"; echo "$3  $2" | sha256sum -c -; }
get "$APPIMAGETOOL_URL" $w/tools/appimagetool "$APPIMAGETOOL_SHA256"
get "$RUNTIME_URL" $w/tools/runtime "$RUNTIME_SHA256"
chmod +x $w/tools/appimagetool
A=$w/AppDir; id=io.github.chiltuipa.Chiltuipa
mkdir -p $A/usr/bin $A/usr/lib/fallback $A/usr/share/doc/chiltuipa $A/usr/share/metainfo $A/usr/share/applications
install -m755 /out/old/chiltuipa $A/usr/bin/chiltuipa
install -m755 /packaging/appimage/AppRun $A/AppRun
# Fallback library (used only when the host lacks it): OpenSSL 3. SQLite is built here and always used.
for so in libssl.so.3 libcrypto.so.3; do cp -L "$(ldconfig -p | sed -n "s|.*$so .*=> ||p" | head -1)" $A/usr/lib/fallback/$so; done
cp /packaging/desktop/$id.desktop $A/$id.desktop; cp /packaging/desktop/$id.desktop $A/usr/share/applications/
sed -i 's|^Exec=.*|Exec=chiltuipa|' $A/$id.desktop
cp /packaging/desktop/icons/256.png $A/$id.png; cp $A/$id.png $A/.DirIcon
cp /packaging/flatpak/$id.metainfo.xml $A/usr/share/metainfo/
sed -i "s|<release version=\"[^\"]*\"|<release version=\"$PKG_VERSION\"|" $A/usr/share/metainfo/$id.metainfo.xml
cp /repo/README.md /out/licenses/THIRD-PARTY-LICENSES.txt /out/licenses/LICENSE /out/licenses/LICENSE.chilpa $A/usr/share/doc/chiltuipa/
get "$SQLITE_URL" $w/sqlite.tar.gz "$SQLITE_SHA256"
tar -xzf $w/sqlite.tar.gz -C $w; mkdir -p $A/usr/lib/sqlite
# The options of Fedora's sqlite, which the program's crate expects (column metadata, unlock notify, session, preupdate hook, FTS, R-tree, math functions).
gcc -O2 -fPIC -shared -Wl,-soname,libsqlite3.so.0 -o $A/usr/lib/sqlite/libsqlite3.so.0 $w/sqlite-autoconf-*/sqlite3.c -lm -ldl -lpthread \
    -DSQLITE_ENABLE_COLUMN_METADATA -DSQLITE_ENABLE_DBSTAT_VTAB -DSQLITE_ENABLE_FTS3 -DSQLITE_ENABLE_FTS3_PARENTHESIS -DSQLITE_ENABLE_FTS4 -DSQLITE_ENABLE_FTS5 -DSQLITE_ENABLE_RTREE -DSQLITE_ENABLE_UNLOCK_NOTIFY -DSQLITE_ENABLE_STAT4 -DSQLITE_ENABLE_PREUPDATE_HOOK -DSQLITE_ENABLE_SESSION -DSQLITE_ENABLE_MATH_FUNCTIONS -DSQLITE_SECURE_DELETE -DSQLITE_USE_URI -DSQLITE_THREADSAFE=1
strip --strip-unneeded $A/usr/lib/sqlite/libsqlite3.so.0
# Every sqlite3 function the program calls must be in it.
LD_LIBRARY_PATH=$A/usr/lib/sqlite ldd -r /out/old/chiltuipa 2>&1 | grep "undefined symbol: sqlite3" && { echo "FAIL: the SQLite built here lacks a function"; exit 1; }
pw=$A/usr/lib/pipewire-fallback; mkdir -p $pw/spa-0.2 $pw/config
cp -L /usr/lib64/libpipewire-0.3.so.0 $pw/
cp -a /usr/lib64/pipewire-0.3 $pw/pipewire-0.3
for d in support audioconvert audiomixer control; do cp -a /usr/lib64/spa-0.2/$d $pw/spa-0.2/$d; done
cp -a /usr/share/pipewire/. $pw/config/
# libssl and libcrypto of AlmaLinux are under the Apache licence 2.0 (OpenSSL 3), SQLite is public domain.
for p in openssl-libs sqlite-libs pipewire-libs; do [ -d /usr/share/licenses/$p ] && cp -r /usr/share/licenses/$p $A/usr/share/doc/chiltuipa/license-$p; done
out=/out/$APPIMAGE_FILE; rm -f "$out" "$out.zsync"
cd /out
ARCH=x86_64 $w/tools/appimagetool --appimage-extract-and-run --runtime-file $w/tools/runtime --no-appstream \
    -u "gh-releases-zsync|chiltuipa|chiltuipa|latest|chiltuipa-*-x86_64.AppImage.zsync" $A "$out"
ls -l "$out" "$out.zsync"
