#!/bin/sh
# Runs inside a fresh container of the target system. Mounted:
#   /pkg      the folder with the packages (read only)
#   /library  the synthetic library (read only)
#   /proof    this folder (read only)
# Arguments: rpm | deb | flatpak
# Installs the package with the system's own tool, runs chiltuipa in tmux,
# plays one track to the file output, compares the first samples with the
# file, quits, removes the package and looks for what is left.
set -u
kind=$1
. /packaging/version.sh
root=/tmp/proofroot; [ "$1" = flatpak ] && root=/mnt/proofroot
fail=0
say() { printf '\n== %s\n' "$*"; }
ok() { printf 'PASS: %s\n' "$*"; }
bad() { printf 'FAIL: %s\n' "$*"; fail=1; }
snapshot() { find / -xdev \( -path /proc -o -path /sys -o -path /tmp -o -path /pkg -o -path /library -o -path /proof \) -prune -o -print 2>/dev/null | sort > "$1"; }

say "system"
. /etc/os-release; echo "$PRETTY_NAME"; ldd --version | head -1

say "tools for the test (tmux)"
case $kind in
  rpm) dnf -y -q install tmux diffutils >/dev/null 2>&1 && ok "tmux installed" || bad "tmux" ;;
  deb) apt-get update -qq >/dev/null 2>&1; DEBIAN_FRONTEND=noninteractive apt-get -y -qq install tmux diffutils >/dev/null 2>&1 && ok "tmux installed" || bad "tmux" ;;
  tarrpm) dnf -y -q install tmux diffutils >/dev/null 2>&1 && ok "tmux installed" || bad "tmux" ;;
  tardeb) apt-get update -qq >/dev/null 2>&1; DEBIAN_FRONTEND=noninteractive apt-get -y -qq install tmux diffutils >/dev/null 2>&1 && ok "tmux installed" || bad "tmux" ;;
  flatpak) dnf -y -q install tmux diffutils flatpak >/dev/null 2>&1 && ok "tmux and flatpak installed" || bad "tmux/flatpak" ;;
esac
rm -rf "$root"; mkdir -p "$root"
cp -r /library/music "$root/music"

say "install"
snapshot /tmp/before.txt
case $kind in
  rpm) dnf -y install /pkg/$RPM_FILE 2>&1 | tail -15; rpm -q chiltuipa && ok "rpm installed" || bad "install"
       rpm -ql chiltuipa; run="chiltuipa" ;;
  deb) apt-get -y install /pkg/$DEB_FILE 2>&1 | tail -15; dpkg -s chiltuipa | grep -E '^(Status|Version|Depends)' && ok "deb installed" || bad "install"
       dpkg -L chiltuipa; run="chiltuipa" ;;
  tarrpm) tar -xzf "/pkg/$TAR_FILE" -C /opt; tardir=/opt/$(tar -tzf "/pkg/$TAR_FILE" | head -1 | cut -d/ -f1); run=$tardir/chiltuipa
          echo "-- libraries missing before:"; ldd $run | grep "not found"
          dnf -y -q install alsa-lib dbus-libs pipewire-libs pulseaudio-libs sqlite-libs openssl3-libs libgcc >/dev/null 2>&1
          echo "-- libraries missing after installing them:"; ldd $run | grep "not found" || ok "all libraries found" ;;
  tardeb) tar -xzf "/pkg/$TAR_FILE" -C /opt; tardir=/opt/$(tar -tzf "/pkg/$TAR_FILE" | head -1 | cut -d/ -f1); run=$tardir/chiltuipa
          echo "-- libraries missing before:"; ldd $run | grep "not found"
          DEBIAN_FRONTEND=noninteractive apt-get -y -qq install libasound2t64 libdbus-1-3 libpipewire-0.3-0t64 libpulse0 libsqlite3-0 libssl3t64 >/dev/null 2>&1
          echo "-- libraries missing after installing them:"; ldd $run | grep "not found" || ok "all libraries found" ;;
  flatpak) flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
       flatpak install --user -y --noninteractive --bundle /pkg/$FLATPAK_FILE 2>&1 | tail -15
       flatpak info --user io.github.chiltuipa.Chiltuipa | head -12 && ok "flatpak installed" || bad "install"
       flatpak info --user --show-permissions io.github.chiltuipa.Chiltuipa
       run="flatpak run --filesystem=$root --env=DBUS_SESSION_BUS_ADDRESS=unix:path=/dev/null --env=CHILPA_DEV=1 --env=CHILPA_CAPTURE_REALTIME=1 --env=TMPDIR=$root io.github.chiltuipa.Chiltuipa" ;;
esac
export TERM=xterm-256color


say "desktop entry and icon (the lock screen and media widget look them up by the name io.github.chiltuipa.Chiltuipa)"
id=io.github.chiltuipa.Chiltuipa
case $kind in
  flatpak) inapp() { flatpak run --command=sh $id -c "$1"; } ;;
  rpm|deb) inapp() { sh -c "$1"; } ;;
  *) inapp() { return 0; } ;;
esac
case $kind in
  rpm|deb)
    zsh=/usr/share/zsh/site-functions; [ $kind = deb ] && zsh=/usr/share/zsh/vendor-completions
    # Asked of the package: container images often leave manual pages out when they install (nodocs, path-exclude).
    { rpm -ql chiltuipa || dpkg -L chiltuipa; } 2>/dev/null | grep -q "^/usr/share/man/man1/chiltuipa\.1" && ok "manual page in the package" || bad "manual page missing"
    for f in /usr/share/bash-completion/completions/chiltuipa $zsh/_chiltuipa /usr/share/fish/vendor_completions.d/chiltuipa.fish; do [ -s "$f" ] && ok "$f installed" || bad "$f missing"; done ;;
esac
case $kind in
  rpm|deb|flatpak)
    if [ $kind = flatpak ]; then base=/app/share; else base=/usr/share; fi
    inapp "test -f $base/applications/$id.desktop" && ok "$id.desktop installed" || bad "$id.desktop missing"
    inapp "grep -qx 'Terminal=true' $base/applications/$id.desktop && grep -qx 'Icon=$id' $base/applications/$id.desktop" && ok "desktop file: Terminal=true, Icon=$id" || bad "desktop file content"
    if [ $kind = flatpak ]; then exp=$HOME/.local/share/flatpak/exports/share; else exp=$base; fi
    if command -v desktop-file-validate >/dev/null 2>&1; then desktop-file-validate $exp/applications/$id.desktop && ok "desktop-file-validate" || bad "desktop-file-validate"; fi
    if command -v appstreamcli >/dev/null 2>&1 && [ -f $exp/metainfo/$id.metainfo.xml ]; then appstreamcli validate --no-net $exp/metainfo/$id.metainfo.xml && ok "appstreamcli validate" || bad "appstreamcli validate"; fi
    inapp "test -s $base/icons/hicolor/scalable/apps/$id.svg" && ok "scalable icon installed" || bad "scalable icon missing"
    for s in 16 32 48 64 128 256; do
      inapp "test -s $base/icons/hicolor/${s}x${s}/apps/$id.png" && ok "icon ${s}x${s}" || bad "icon ${s}x${s} missing"
    done ;;
esac

say "version and probe"
case $kind in flatpak) flatpak run io.github.chiltuipa.Chiltuipa --version ;; *) ${run:-chiltuipa} --version ;; esac | tee "$root/version.out"
grep -q '^chiltuipa [0-9]' "$root/version.out" && ok "--version printed" || bad "--version"
want="chiltuipa $PKG_VERSION (${EXPECT_COMMIT:-$PKG_COMMIT})"
grep -qxF "$want" "$root/version.out" && ok "--version says: $want" || bad "--version is not: $want"
tmux -f /dev/null kill-server 2>/dev/null
tmux -f /dev/null new-session -d -s probe -x 80 -y 24 "$run --probe > $root/probe.out 2>&1; echo done >> $root/probe.out; sleep 30"
i=0; while ! grep -q '^done' "$root/probe.out" 2>/dev/null && [ $i -lt 150 ]; do sleep 0.2; i=$((i+1)); done
cat "$root/probe.out"
grep -q 'every_key=' "$root/probe.out" && ok "--probe answered" || bad "--probe"
tmux kill-server 2>/dev/null

say "play to the file output in tmux"
if [ $kind = flatpak ]; then
  cmd="$run --add $root/music --output file:capture --log $root/log; echo left with \$?; sleep 60"
else
  cmd="env -u DISPLAY -u WAYLAND_DISPLAY DBUS_SESSION_BUS_ADDRESS=unix:path=/dev/null CHILPA_DEV=1 CHILPA_CAPTURE_REALTIME=1 XDG_CONFIG_HOME=$root/config XDG_DATA_HOME=$root/data XDG_CACHE_HOME=$root/cache TMPDIR=$root $run --add $root/music --output file:capture --log $root/log; echo left with \$?; sleep 60"
fi
T="tmux -S $root/tmux -f /dev/null"
$T new-session -d -s chilpa -x 80 -y 24 "$cmd"
waitfor() { i=0; while ! $T capture-pane -p -t chilpa | grep -q -- "$1" && [ $i -lt 400 ]; do sleep 0.2; i=$((i+1)); done
  $T capture-pane -p -t chilpa | grep -q -- "$1" && ok "screen shows: $1" || { bad "never saw: $1"; $T capture-pane -p -t chilpa; }; }
waitfor "Morning Field"
$T send-keys -t chilpa Enter; waitfor "1  Dew"
$T send-keys -t chilpa Enter; waitfor "Dew"; waitfor "0:03"
$T send-keys -t chilpa Space
$T capture-pane -p -t chilpa > $root/screen.txt; cat $root/screen.txt
sleep 0.5
$T send-keys -t chilpa C-q
waitfor "left with 0"
$T kill-server 2>/dev/null

say "compare the first samples"
cap=$root/chilpa-capture.raw
wav="$root/music/Anna Bell/Morning Field/1 Dew.wav"
ls -l "$cap" 2>&1
n=$((2*44100*4))
off=$(( $(grep -obUa data "$wav" | head -1 | cut -d: -f1) + 8 ))
if [ -f "$cap" ] && [ "$(stat -c %s "$cap")" -gt $n ] && cmp -n $n -i 0:$off "$cap" "$wav"; then ok "first $n bytes (2 s) identical to the file"; else bad "samples differ or are missing"; fi
grep -q "first frame after" "$root/log" && ok "log has first frame" || bad "log"

say "remove"
case $kind in
  rpm) dnf -y remove chiltuipa 2>&1 | tail -5; rpm -q chiltuipa >/dev/null 2>&1 && bad "still installed" || ok "removed" ;;
  deb) apt-get -y purge chiltuipa 2>&1 | tail -3; apt-get -y autoremove --purge 2>&1 | tail -2; dpkg -s chiltuipa >/dev/null 2>&1 && bad "still installed" || ok "removed" ;;
  tarrpm|tardeb) rm -rf "$tardir"; ok "removed (deleted the folder)" ;;
  flatpak) flatpak uninstall --user -y --noninteractive io.github.chiltuipa.Chiltuipa 2>&1 | tail -5; flatpak list --user --app | grep -q Chiltuipa && bad "still installed" || ok "removed" ;;
esac
snapshot /tmp/after.txt
say "leftovers (files only in the after list, outside package manager and cache folders)"
left=$(comm -13 /tmp/before.txt /tmp/after.txt | grep -Ev '^/(var/(cache|log|lib/(dnf|rpm|apt|dpkg|flatpak|systemd))|root/\.(cache|local/share/flatpak)|run|etc/ld\.so\.cache|etc/[a-z]+-$|etc/rc[0-9S]\.d/|var/lib/dbus/machine-id|usr/lib/sysimage|etc/systemd/)')
leftfiles=$(printf "%s\n" "$left" | while IFS= read -r p; do [ -d "$p" ] || echo "$p"; done)
leftdirs=$(printf "%s\n" "$left" | while IFS= read -r p; do [ -d "$p" ] && echo "$p"; done)
# Files that another installed package owns are that package's, not ours.
owner() { case $kind in deb|tardeb) { dpkg -S "$1" || dpkg -S "${1#/usr}"; } 2>/dev/null | head -1 | sed 's/:.*//' ;; rpm|tarrpm) rpm -qf "$1" 2>/dev/null | grep -v 'not owned' | head -1 ;; esac; }
owned=$(printf "%s\n" "$leftfiles" | while IFS= read -r p; do owner "$p"; done | sort | uniq -c)
[ -n "$owned" ] && { echo "left files owned by other installed packages (not ours):"; echo "$owned"; }
leftfiles=$(printf "%s\n" "$leftfiles" | while IFS= read -r p; do [ -n "$(owner "$p")" ] || echo "$p"; done)
[ -n "$leftdirs" ] && { echo "folders left behind (a dependency's, or ours if the path says chilpa):"; echo "$leftdirs"; }
if [ -z "$leftfiles" ] && ! echo "$leftdirs" | grep -qi chilpa; then ok "no file and no chilpa folder left"; else echo "$leftfiles"; bad "leftovers listed above"; fi
echo; [ $fail = 0 ] && echo "RESULT: PASS ($kind)" || echo "RESULT: FAIL ($kind)"
exit $fail
