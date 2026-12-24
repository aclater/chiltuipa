#!/bin/sh
# In the flatpak container: flatpak-builder, then one bundle file.
set -eu
export HOME=/work/home
mkdir -p "$HOME"
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
cp /packaging/flatpak/io.github.aclater.ChilpaTui.yml /work/
cd /work
flatpak-builder --user --install-deps-from=flathub --force-clean --disable-rofiles-fuse \
  --jobs="$JOBS" --state-dir=/work/state --repo=/work/repo /work/builddir io.github.aclater.ChilpaTui.yml
flatpak build-bundle /work/repo /out/io.github.aclater.ChilpaTui-0.1.0.x86_64.flatpak io.github.aclater.ChilpaTui \
  --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo
ls -l /out/*.flatpak
