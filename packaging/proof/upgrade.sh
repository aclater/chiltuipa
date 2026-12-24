#!/bin/sh
# Inside a fresh Fedora container: the first prerelease's rpm (chilpa-tui) is
# installed, then the new rpm; the old package must be replaced cleanly.
# /old holds chilpa-tui-0.1.0-1.x86_64.rpm, /pkg the new one.
set -u
dnf -y -q install /old/chilpa-tui-0.1.0-1.x86_64.rpm >/dev/null 2>&1; rpm -q chilpa-tui && ls -l /usr/bin/chilpa-tui
dnf -y install /pkg/chiltuipa-0.1.0-1.x86_64.rpm 2>&1 | grep -E "Upgrading|Installing|Removing|Obsolet|Replac|Complete|Error|Problem" 
echo "--- after"
rpm -q chilpa-tui && echo "FAIL: old package still installed" || echo "PASS: old package gone"
rpm -q chiltuipa && echo "PASS: new package installed" || echo "FAIL: new package missing"
[ -e /usr/bin/chilpa-tui ] && echo "FAIL: old binary still there" || echo "PASS: old binary gone"
chiltuipa --version
rpm -q --whatprovides chilpa-tui
