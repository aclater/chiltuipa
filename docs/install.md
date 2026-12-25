# Install, system by system

One line to copy for each system. The names are those of release 0.4.0; the newest is always on the [install page](https://chiltuipa.github.io/chiltuipa/install/) (its checksums come from the release, and so do the file names). All files are x86_64 only and are on the [releases page](https://github.com/chiltuipa/chiltuipa/releases/latest) with `SHA256SUMS`. The right column says what was tried; "not tried" means exactly that.

The commands that start with `curl` below download a file and need nothing else; check it with `sha256sum -c SHA256SUMS` in the same folder (after downloading `SHA256SUMS` too). Nothing here pipes a download into a shell.

| System | What to run | Tried |
| --- | --- | --- |
| Fedora 44, Fedora 45 | `sudo dnf copr enable aclater/chiltuipa` and `sudo dnf install chiltuipa` (the COPR follows every release) | yes, Fedora 44 and 45 containers (the archive and the AppImage; the COPR rpm has its own proof) |
| Debian 12, Debian 13, Ubuntu 24.04 | `curl -fLO https://github.com/chiltuipa/chiltuipa/releases/download/v0.4.0/chiltuipa_0.4.0-1_amd64.deb` then `sudo apt install ./chiltuipa_0.4.0-1_amd64.deb` | yes, containers |
| Linux Mint 22 | the same deb (Mint 22 is Ubuntu 24.04 underneath) | not tried on Mint itself |
| Ubuntu 22.04, Linux Mint 21 | the AppImage, see "Any Linux" below. The deb is refused there: Ubuntu 22.04 has PipeWire 0.3.48 and SQLite 3.37, the program needs 0.3.50 and 3.38 | AppImage yes, Ubuntu 22.04 container; deb refusal shown; Mint 21 not tried on Mint itself |
| RHEL 9 and 10, AlmaLinux 9 and 10, Rocky Linux 9 and 10 | `sudo dnf install alsa-lib pipewire-libs pulseaudio-libs dbus-libs bubblewrap`, then the AppImage (see below). RHEL 9, Alma 9 and Rocky 9 have SQLite 3.34, so the archive is not enough there | AlmaLinux and Rocky 9 and 10 containers; RHEL itself not tried |
| openSUSE Leap 15.6, Tumbleweed | `sudo zypper install libasound2 libpipewire-0_3-0 libpulse0 libdbus-1-3 bubblewrap`, then the AppImage | containers |
| Arch Linux, Manjaro | AUR package `chiltuipa-bin` (`yay -S chiltuipa-bin`) once it is published, see [packaging/aur](../packaging/aur/README.md); before that `sudo pacman -S alsa-lib libpipewire libpulse bubblewrap` and the AppImage | AUR package built, checked with namcap, installed and started in an Arch container; not published; Manjaro not tried |
| Any x86_64 Linux: AppImage | `curl -fLO https://github.com/chiltuipa/chiltuipa/releases/download/v0.4.0/chiltuipa-0.4.0-x86_64.AppImage`, `chmod +x chiltuipa-0.4.0-x86_64.AppImage`, `./chiltuipa-0.4.0-x86_64.AppImage`. Without FUSE: add `--appimage-extract-and-run`. About 28 MB | every system above in extract-and-run mode; through FUSE on Ubuntu 22.04, Debian 12, Leap 15.6, Arch and Fedora 45 only |
| Any Linux with Flatpak | `flatpak install --user ./io.github.chiltuipa.Chiltuipa-0.4.0.x86_64.flatpak` and `flatpak run io.github.chiltuipa.Chiltuipa` | Fedora container (prove-flatpak.sh); not Flathub |
| Any Linux, the archive | unpack `chiltuipa-0.4.0-x86_64-linux.tar.gz`, install the libraries of your system (README, "The plain archive"), run `./chiltuipa` | same systems as the deb, plus Fedora, RHEL 10, Rocky 10, openSUSE and Arch |
| macOS, Windows | coming: [#221](https://github.com/chiltuipa/chiltuipa/issues/221), [#224](https://github.com/chiltuipa/chiltuipa/issues/224) | |

The libraries inside the AppImage (SQLite, OpenSSL 3 as a fallback, a PipeWire client library as a fallback) get security fixes only with our releases, not with your system's updates.

Updating the plain archive over an older one is harmless: the folder inside carries the version, so the old folder is not touched; delete it when you no longer need it. Updating the deb from 0.3.0 to a newer version is proved in packaging/proof/upgrade.sh (see the pull request); the newer deb needs SQLite 3.38 and PipeWire 0.3.50, which Debian 12 and newer have.

After installing: `chiltuipa --add ~/Music` once, then `chiltuipa`. The [guide](guide.md) has the rest. To update, use your system's tool (Fedora: `sudo dnf update`), install the newer file the same way, or run AppImageUpdate on the AppImage. To remove: `sudo dnf remove chiltuipa`, `sudo apt purge chiltuipa`, `flatpak uninstall io.github.chiltuipa.Chiltuipa`, or delete the AppImage; your library stays, see [Remove everything](guide.md#remove-everything).

How the deb, the archive and the AppImage are built, and the lowest system each needs, is in [releasing](releasing.md#the-oldest-system).
