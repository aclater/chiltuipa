# Runs flatpak-builder; the runtime and SDK come from Flathub at build time.
FROM registry.fedoraproject.org/fedora:45
RUN dnf -y install --setopt=install_weak_deps=False flatpak flatpak-builder git-core elfutils tar xz fuse3 bubblewrap && dnf clean all
