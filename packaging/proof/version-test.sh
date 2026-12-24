#!/bin/sh
# Test of packaging/version.sh in a throwaway repository: the count, the refusal of a shallow clone,
# the override from the environment, and the agreement of the file names.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
dir=$(mktemp -d); trap 'rm -rf "$dir"' EXIT
fail=0
check() { # name want got
    if [ "$2" = "$3" ]; then echo "ok:   $1"; else echo "FAIL: $1: wanted '$2', got '$3'"; fail=1; fi
}
git init -q "$dir/r"; cd "$dir/r"
git config user.name t; git config user.email t@example.invalid
for i in 1 2 3; do echo "$i" > f; git add f; git commit -q -m "c$i"; done
unset PKG_VERSION PKG_COMMIT RELEASE RPM_FILE DEB_FILE TAR_FILE FLATPAK_FILE
check "three commits are 0.1.3" 0.1.3 "$(. "$here/version.sh" && echo "$PKG_VERSION")"
check "rpm name" chiltuipa-0.1.3-1.x86_64.rpm "$(. "$here/version.sh" && echo "$RPM_FILE")"
check "deb name" chiltuipa_0.1.3-1_amd64.deb "$(. "$here/version.sh" && echo "$DEB_FILE")"
check "archive name" chiltuipa-0.1.3-x86_64-linux.tar.gz "$(. "$here/version.sh" && echo "$TAR_FILE")"
check "flatpak name" io.github.aclater.Chiltuipa-0.1.3.x86_64.flatpak "$(. "$here/version.sh" && echo "$FLATPAK_FILE")"
check "commit has 8 characters" 8 "$(. "$here/version.sh" && printf %s "$PKG_COMMIT" | wc -c | tr -d ' ')"
echo 4 > f; git commit -q -am c4
check "four commits are 0.1.4" 0.1.4 "$(. "$here/version.sh" && echo "$PKG_VERSION")"
# the environment wins, as inside the build containers (no git there)
check "environment override" 0.1.99 "$(PKG_VERSION=0.1.99 PKG_COMMIT=abcd1234 sh -c '. "$1/version.sh"; echo "$PKG_VERSION"' x "$here")"
# a shallow clone is refused
git clone -q --depth 1 "file://$dir/r" "$dir/shallow"
if (cd "$dir/shallow" && sh -c '. "$1/version.sh"' x "$here") >/dev/null 2>&1; then
    echo "FAIL: a shallow clone was accepted"; fail=1
else
    echo "ok:   a shallow clone is refused"
fi
if [ "$fail" = 0 ]; then echo "version.sh: all tests passed"; else echo "version.sh: tests failed"; exit 1; fi
