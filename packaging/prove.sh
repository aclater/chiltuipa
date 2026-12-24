#!/bin/bash
# Proof in a fresh container of the target system:
#   packaging/prove.sh rpm registry.fedoraproject.org/fedora:45
#   packaging/prove.sh deb docker.io/library/debian:13
# Needs the packages and the library from packaging/build.sh in build/out.
set -euo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)
work=${WORK:-$repo/build}
kind=$1; image=$2
extra=()
if [ "$kind" = flatpak ]; then extra=(--security-opt seccomp=unconfined --security-opt unmask=ALL --cap-add=SYS_ADMIN --cap-add=NET_ADMIN --device /dev/fuse); fi
podman run --rm -t --memory=8g --cpus=8 --security-opt label=disable "${extra[@]}" \
    -v "$work/out:/pkg:ro" -v "$work/out/library:/library:ro" -v "$repo/packaging/proof:/proof:ro" \
    "$image" sh /proof/prove.sh "$kind"
