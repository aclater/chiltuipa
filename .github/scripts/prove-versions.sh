#!/bin/bash
# Proves the order of the versions: a preview is newer than the last demo
# package, older than the next real versions, and newer than the preview before.
#   prove-versions.sh BUILDER_IMAGE VERSION RELEASE SNAPSHOT
# The rpm side is compared by rpm itself (in the image), the deb side by dpkg.
set -euo pipefail
image=$1; version=$2; release=$3; snapshot=$4
rpm_new="$version^$snapshot-$release"
deb_new="$version+git$snapshot-$release"
# The same build one run later, and one day later.
n=${snapshot#*.}; n=${n%%.*}
next=$(( n + 1 ))
rpm_later="$version^${snapshot%%.*}.$next.gffffffff-$release"
deb_later="$version+git${snapshot%%.*}.$next.gffffffff-$release"

rpmcmp() { # a b: prints -1, 0 or 1
    podman run --rm "$image" rpm --eval "%{lua: print(rpm.vercmp('$1', '$2'))}"
}
rpm_check() { # a op b
    got=$(rpmcmp "$1" "$3")
    case $2 in gt) want=1;; lt) want=-1;; esac
    [ "$got" = "$want" ] || { echo "FAIL rpm: $1 is not $2 $3 (rpm says $got)"; exit 1; }
    echo "rpm:  $1 $2 $3"
}
deb_check() {
    dpkg --compare-versions "$1" "$2" "$3" || { echo "FAIL deb: $1 is not $2 $3"; exit 1; }
    echo "deb:  $1 $2 $3"
}
rpm_check "$rpm_new" gt "0.1.0-2"
rpm_check "$rpm_new" gt "0.1.0-1"
rpm_check "$rpm_later" gt "$rpm_new"
rpm_check "$rpm_new" lt "0.1.1-1"
rpm_check "$rpm_new" lt "0.2.0-1"
rpm_check "$rpm_new" lt "1.0.0-1"
deb_check "$deb_new" gt "0.1.0-2"
deb_check "$deb_new" gt "0.1.0-1"
deb_check "$deb_later" gt "$deb_new"
deb_check "$deb_new" lt "0.1.1-1"
deb_check "$deb_new" lt "0.2.0-1"
deb_check "$deb_new" lt "1.0.0-1"
# Not true, and said here so that nobody relies on it: a preview sorts above 0.1.0-3.
rpm_check "$rpm_new" gt "0.1.0-3"
deb_check "$deb_new" gt "0.1.0-3"
echo "Versions sort: $version-2 < previews < 0.1.1, 0.2.0, 1.0.0. A real 0.1.0-N (same version, higher release) would sort BELOW the previews."
