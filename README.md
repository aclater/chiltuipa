# chilpa-tui

**This is an unofficial, unfinished prototype, written with AI agents (see MODELS.md). It is not made or endorsed by the Chilpa project. Problems with it go to this repository, not to Chilpa.**

A terminal frontend for [Chilpa](https://github.com/vicrodh/chilpa), a music player under the MIT licence. It is built on Chilpa's `chilpa-api` crate and on nothing else of Chilpa's. It exists to find out whether the idea holds. The Chilpa copyright line and licence text are kept in `LICENSE`.

- `chilpa-tui/`: the crate. It belongs in Chilpa's workspace as `crates/chilpa-tui`.
- `patches/`: the whole change to Chilpa: one line in the workspace's member list, and the lock file.
- `packaging/`: the recipes for the .deb, .rpm and Flatpak, and the script that builds them.
- `MODELS.md`: which models wrote it.

## Install

**The packages follow: they are not on the release page yet.** The commands below are what they will be.

Download the file of your system from the [prerelease](https://github.com/aclater/chilpa-tui/releases/tag/v0.1.0-demo.1), check it against `SHA256SUMS`, and install it with the system's own tool. All three are x86_64 only.

| System | Command |
| --- | --- |
| Fedora 45 | `sudo dnf install ./chilpa-tui-0.1.0-1.x86_64.rpm` |
| Debian 13, Ubuntu 24.04 | `sudo apt install ./chilpa-tui_0.1.0-1_amd64.deb` |
| Flatpak (any distribution) | `flatpak install --user ./io.github.aclater.ChilpaTui-0.1.0.x86_64.flatpak` |

The package is called `chilpa-tui` and the program `chilpa-tui`. It owns no file of the Chilpa packages and does not conflict with them.

The Flatpak is started with `flatpak run io.github.aclater.ChilpaTui`. It has its own profile (`~/.var/app/io.github.aclater.ChilpaTui`), separate from an installed desktop Chilpa, so it does not share the library, queue or settings with it. The rpm and deb use Chilpa's own profile (below).

Flatpak permissions, each with its reason:

| Permission | Why |
| --- | --- |
| `--socket=pulseaudio` | sound through the session's PulseAudio-compatible socket |
| `--filesystem=xdg-run/pipewire-0:ro` | PipeWire's own socket, which Chilpa's PipeWire output connects to |
| `--device=all` | the sound cards in `/dev/snd` for the direct ALSA output; this also allows the graphics device nodes, which a terminal program does not use |
| `--filesystem=xdg-music:ro` | the music folder, read only; other folders need an override such as `flatpak override --user --filesystem=/path/to/folder:ro io.github.aclater.ChilpaTui` |

No network, no home directory, no session bus names beyond Flatpak's defaults. Chilpa's exclusive mode asks the session bus for the sound card's reservation name (`org.freedesktop.ReserveDevice1.*`); the Flatpak does not have it and Chilpa then opens the card without a reservation.

## Use

    chilpa-tui --add ~/Music      once, to add a folder
    chilpa-tui

`?` lists the keys and `:` opens the command line. Both come from Chilpa: the vi keymap unless you chose another one in Chilpa. `chilpa-tui --probe` says what the terminal can show, `--art cells` or `--art off` overrides it, and `NO_COLOR` is respected. Chilpa's messages go to `~/.local/state/chilpa/chilpa-tui.log`.

The rpm and deb version uses Chilpa's own profile, so it shares the library, the queue and the settings with an installed desktop Chilpa, and only one of the two should run at a time.

## What is missing

Settings, playlists, folders, genres, ratings and translations are not there. It plays, searches, queues and shows covers; it is not a replacement for Chilpa.

## What is not tested

- A real sound card. Everything was played to Chilpa's file output (a development output, enabled with `CHILPA_DEV=1`) and compared with the source file; no sound has been heard from a card, through PulseAudio or through PipeWire.
- A large library. The tests use a small synthetic one.
- The Flatpak and the packages on anything but the systems named above, and on any architecture but x86_64.

## Covers

| Terminal | What is drawn | Seen working |
| --- | --- | --- |
| kitty 0.48.2 | kitty protocol, full resolution | yes, also inside tmux 3.8 |
| xterm 411 (as VT340) | sixel, full resolution | yes |
| VTE 0.84 (GNOME Terminal, Ptyxis) | 2x4 block characters in 24-bit color | yes, in Xfce's terminal on VTE 0.84.3 |
| iTerm2, WezTerm | iTerm2 protocol | not tried |
| others | sixel or kitty if they answer to it, else 2x2 blocks | not tried |

VTE 0.84.1 has no picture protocol: its sixel handler is empty, `vte_terminal_set_enable_sixel` does nothing, the getter always returns false, and its device attributes do not list sixel.

Inside tmux, `ratatui-image` turns `allow-passthrough` on for the pane.

## Build

Against Chilpa commit `13cd9b4b` (0.1.5):

    ./setup.sh /path/to/a/chilpa/clone
    cd /path/to/a/chilpa/clone && cargo build --release -p chilpa-tui

Qt is not needed. The tests are `cargo test --release -p chilpa-tui`; they need `tmux`, make their own library and play to a file.

To build all three packages from a clean clone of this repository, with podman and nothing else installed on the host:

    packaging/build.sh

The deb is built on Ubuntu 24.04 so that its glibc is the oldest it has to run on. The Flatpak build fetches the Rust crates at build time, as `Cargo.lock` names them. `packaging/proof/prove.sh` is the install, run and remove check used for the release.

## Licences

`LICENSE` is the MIT text with the Chilpa copyright line. Every package also carries Chilpa's licence and the licences of the Rust crates linked into the program (`THIRD-PARTY-LICENSES.txt`).
