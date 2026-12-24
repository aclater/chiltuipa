#!/bin/sh
# Fails when the Flatpak manifest loses a permission the program needs:
# the network (servers, radio, streaming plugins) and the sound card reservation.
set -eu
manifest=$(dirname "$0")/../../packaging/flatpak/io.github.aclater.Chiltuipa.yml
for wanted in '--share=network' '--own-name=org.freedesktop.ReserveDevice1.*' '--socket=pulseaudio'; do
    grep -qF -- "  - $wanted" "$manifest" || { echo "missing in $manifest: $wanted" >&2; exit 1; }
done
echo "flatpak permissions are in the manifest"
