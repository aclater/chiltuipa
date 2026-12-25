# Install, system by system

One line to copy for each system. The names are those of release 0.4.0; the newest is always on the [install page](https://chiltuipa.github.io/chiltuipa/install/) (its checksums come from the release, and so do the file names). All files are x86_64 only and are on the [releases page](https://github.com/chiltuipa/chiltuipa/releases/latest) with `SHA256SUMS`. The right column says what was tried; "not tried" means exactly that.

The commands that start with `curl` below download a file and need nothing else; check it with `sha256sum -c SHA256SUMS` in the same folder (after downloading `SHA256SUMS` too). Nothing here pipes a download into a shell.

| System | What to run | Tried |
| --- | --- | --- |
| Fedora 44, Fedora 45 | `sudo dnf copr enable aclater/chiltuipa` and `sudo dnf install chiltuipa` (the COPR follows every release) | yes, Fedora 44 and 45 containers (the COPR rpm has its own proof) |
| Debian 12, Debian 13, Ubuntu 24.04 | `curl -fLO https://github.com/chiltuipa/chiltuipa/releases/download/v0.4.0/chiltuipa_0.4.0-1_amd64.deb` then `sudo apt install ./chiltuipa_0.4.0-1_amd64.deb` | yes, containers |
| Linux Mint 22 | the same deb (Mint 22 is Ubuntu 24.04 underneath) | not tried on Mint itself |
| Ubuntu 22.04, Linux Mint 21 | `https://github.com/chiltuipa/chiltuipa/releases/download/v0.4.0/chiltuipa_0.4.0-1_ubuntu22.04_amd64.deb`, then `sudo apt install ./FILE`. The plain deb is refused there (PipeWire 0.3.48, SQLite 3.37; the program needs 0.3.50 and 3.38); this one brings its own two libraries in /usr/lib/chiltuipa | Ubuntu 22.04 container; Mint 21 not tried on Mint itself |
| RHEL 10, AlmaLinux 10, Rocky Linux 10 | `https://github.com/chiltuipa/chiltuipa/releases/download/v0.4.0/chiltuipa-0.4.0-1.generic.x86_64.rpm`, then `sudo dnf install ./FILE` | AlmaLinux 10 and Rocky 10 containers; RHEL itself not tried |
| RHEL 9, AlmaLinux 9, Rocky Linux 9 | `https://github.com/chiltuipa/chiltuipa/releases/download/v0.4.0/chiltuipa-0.4.0-1.rhel9.x86_64.rpm`, then `sudo dnf install ./FILE`. Their SQLite is 3.34; this one brings its own in /usr/lib/chiltuipa | AlmaLinux 9 and Rocky 9 containers; RHEL itself not tried |
| openSUSE Leap 15.6, Tumbleweed | `https://github.com/chiltuipa/chiltuipa/releases/download/v0.4.0/chiltuipa-0.4.0-1.generic.x86_64.rpm`, then `sudo zypper install --allow-unsigned-rpm ./FILE` | containers |
| Arch Linux, Manjaro | `https://github.com/chiltuipa/chiltuipa/releases/download/v0.4.0/chiltuipa-bin-0.4.0-1-x86_64.pkg.tar.zst`, then `sudo pacman -U ./FILE`. The AUR package `chiltuipa-bin` follows once it is published, see [packaging/aur](../packaging/aur/README.md) | Arch container (pacman -U); Manjaro not tried |
| **If nothing above fits** | | |
| Any x86_64 Linux: AppImage | `https://github.com/chiltuipa/chiltuipa/releases/download/v0.4.0/chiltuipa-0.4.0-x86_64.AppImage`, `chmod +x`, run it. Without FUSE: add `--appimage-extract-and-run`. About 28 MB | every system above in extract-and-run mode; through FUSE on Ubuntu 22.04, Debian 12, Leap 15.6, Arch and Fedora 45 only |
| Any Linux with Flatpak | `flatpak install --user ./io.github.chiltuipa.Chiltuipa-0.4.0.x86_64.flatpak` and `flatpak run io.github.chiltuipa.Chiltuipa` | Fedora container (prove-flatpak.sh); not Flathub |
| Any Linux, the archive | unpack `chiltuipa-0.4.0-x86_64-linux.tar.gz`, install the libraries of your system (README, "The plain archive"), run `./chiltuipa` | Debian, Ubuntu, Fedora, RHEL 10, Rocky 10, openSUSE and Arch |
| macOS, Windows | coming: [#221](https://github.com/chiltuipa/chiltuipa/issues/221), [#224](https://github.com/chiltuipa/chiltuipa/issues/224) | |

The libraries inside the AppImage (SQLite, OpenSSL 3 as a fallback, a PipeWire client library as a fallback) get security fixes only with our releases, not with your system's updates.

Updating the plain archive over an older one is harmless: the folder inside carries the version, so the old folder is not touched; delete it when you no longer need it. Updating the deb from 0.3.0 to a newer version is proved in packaging/proof/upgrade.sh (see the pull request); the newer deb needs SQLite 3.38 and PipeWire 0.3.50, which Debian 12 and newer have.

After installing: `chiltuipa --add ~/Music` once, then `chiltuipa`. The [guide](guide.md) has the rest. To update, use your system's tool (Fedora: `sudo dnf update`), install the newer file the same way, or run AppImageUpdate on the AppImage. To remove: `sudo dnf remove chiltuipa`, `sudo apt purge chiltuipa`, `flatpak uninstall io.github.chiltuipa.Chiltuipa`, or delete the AppImage; your library stays, see [Remove everything](guide.md#remove-everything).

How the deb, the archive and the AppImage are built, and the lowest system each needs, is in [releasing](releasing.md#the-oldest-system).

## Libraries that come with a package

The packages for Ubuntu 22.04 / Linux Mint 21 and for RHEL, AlmaLinux and Rocky 9 carry a SQLite (and the first also a PipeWire client library, used only when the system's is older than 0.3.50) in `/usr/lib/chiltuipa`. They are found through the small script `/usr/bin/chiltuipa` and used by chiltuipa only; no library of the system is replaced. They get security fixes **only with our releases**, not with the updates of your system. The same holds for the libraries inside the AppImage.

## Beta

Release candidates and builds between releases are in a second COPR repository for Fedora 44 and 45. To try it: `sudo dnf copr enable aclater/chiltuipa-beta` and `sudo dnf upgrade --refresh chiltuipa`. To go back to the releases: `sudo dnf copr disable aclater/chiltuipa-beta` and `sudo dnf distro-sync chiltuipa`.

## The rpm brings the package source

The Fedora rpm of a release (the file on the release page and the COPR build alike) installs the COPR repository file `/etc/yum.repos.d/_copr:copr.fedorainfracloud.org:aclater:chiltuipa.repo`, the same file `sudo dnf copr enable aclater/chiltuipa` writes, so that updates come with your system's. `sudo dnf copr disable aclater/chiltuipa` switches it off, and the choice stays over updates (it is a configuration file the package does not overwrite). Removing the package removes the file. The rpms for RHEL, openSUSE and the others bring no such file: COPR has no proved target for them yet.
