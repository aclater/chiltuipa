#!/bin/bash
# Builds the rpm, the deb and the Flatpak bundle from a clean clone of this
# repository. Needs git, perl and podman, and a network. Nothing else is
# installed on the host: the tools are in containers.
#
#   packaging/build.sh
#
# Steps: rpm, deb, flatpak (default: all). Results: build/out/*.rpm, *.deb, *.flatpak and SHA256SUMS.
# WORK=/some/folder moves the build folder; JOBS=n sets the compiler jobs.
set -euo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)
work=${WORK:-$repo/build}
jobs=${JOBS:-8}
chilpa_url=${CHILPA_URL:-https://github.com/vicrodh/chilpa.git}
mkdir -p "$work"/{cargo,out,target-rpm,target-deb,flatpak}
cd "$repo"
packaging=$repo/packaging

# Chilpa at the commit the crate was written for, with the crate in it.
if [ -d "$work/chilpa/.git" ]; then
    git -C "$work/chilpa" reset --hard --quiet
    git -C "$work/chilpa" clean -fdq
else
    git clone --quiet "$chilpa_url" "$work/chilpa"
fi
"$repo/setup.sh" "$work/chilpa"

podman build -q -t chilpa-tui-builder -f "$packaging/containers/builder.Containerfile" "$packaging/containers"
podman build -q -t chilpa-tui-deb -f "$packaging/containers/deb.Containerfile" "$packaging/containers"
podman build -q -t chilpa-tui-flatpak -f "$packaging/containers/flatpak.Containerfile" "$packaging/containers"

run() { # image script target-folder [extra podman arguments]
    image=$1; script=$2; target=$3; shift 3
    podman run --rm --memory=8g --cpus=8 --security-opt label=disable "$@" \
        -v "$work/chilpa:/src" -v "$work/cargo:/cargo" -v "$target:/target" -v "$work/out:/out" \
        -v "$repo:/repo:ro" -v "$packaging:/packaging:ro" \
        -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/target -e JOBS="$jobs" -e HOME=/tmp \
        "$image" sh "/packaging/inside/$script"
}

steps=${*:-all}
wants() { case " $steps " in *" all "*|*" $1 "*) return 0;; esac; return 1; }

if wants rpm; then
    run chilpa-tui-builder licenses.sh "$work/target-rpm"
    run chilpa-tui-builder library.sh "$work/target-rpm"
    run chilpa-tui-builder rpm.sh "$work/target-rpm"
fi
if wants deb; then run chilpa-tui-deb deb.sh "$work/target-deb"; fi
if wants flatpak; then
    # The Flatpak build gets the licence texts and the metadata inside the source folder.
    rm -rf "$work/chilpa/_pkg"; mkdir "$work/chilpa/_pkg"
    cp "$work"/out/licenses/{LICENSE,LICENSE.chilpa,THIRD-PARTY-LICENSES.txt} "$repo/README.md" \
       "$packaging/flatpak/io.github.aclater.ChilpaTui.metainfo.xml" "$work/chilpa/_pkg/"
    # flatpak-builder needs to make user namespaces inside the container.
    podman run --rm --memory=8g --cpus=8 --security-opt label=disable --security-opt seccomp=unconfined --security-opt unmask=ALL \
        --cap-add=SYS_ADMIN --cap-add=NET_ADMIN --device /dev/fuse \
        -v "$work/flatpak:/work" -v "$work/out:/out" -v "$repo:/repo:ro" -v "$packaging:/packaging:ro" \
        -v "$work/chilpa:/work/chilpa-src:ro" -e JOBS="$jobs" \
        chilpa-tui-flatpak sh /packaging/inside/flatpak.sh
fi

cd "$work/out"
rm -f SHA256SUMS
sha256sum $(ls *.rpm *.deb *.flatpak 2>/dev/null) > SHA256SUMS
cat SHA256SUMS
