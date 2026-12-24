#!/bin/sh
# Inside a fresh Fedora container: an older chiltuipa rpm is installed, then the new one is put on
# top with dnf upgrade; the old package must be replaced by the new one, with nothing left of it.
#   upgrade.sh OLD_RPM NEW_RPM         (files in /pkg and /old, names as arguments)
set -u
old=$1; new=$2
fail=0
ok() { echo "PASS: $*"; }
bad() { echo "FAIL: $*"; fail=1; }
dnf -y -q install "/old/$old" >/dev/null 2>&1 && rpm -q chiltuipa || bad "the old package did not install"
before=$(rpm -q chiltuipa)
dnf -y upgrade "/pkg/$new" 2>&1 | grep -E "Upgrading|Installing|Removing|Complete|Error|Problem"
after=$(rpm -q chiltuipa)
[ "$before" != "$after" ] && ok "$before became $after" || bad "still $after"
[ "$(rpm -q chiltuipa | wc -l)" = 1 ] && ok "one chiltuipa installed" || bad "two chiltuipa installed"
chiltuipa --version
rpm -V chiltuipa && ok "files verify" || bad "rpm -V"
[ $fail = 0 ] && echo "RESULT: PASS (upgrade from $old)" || echo "RESULT: FAIL (upgrade from $old)"
exit $fail
