<img src="packaging/desktop/icons/64.png" width="64" height="64" alt="Chiltuipa's icon: a prompt sign and a wasp made of level bars">

# chiltuipa

*chil-TWEE-pah*

**Chilpa in your terminal: your library, your music servers and your plugins, with vi keys and real album covers.**

Runs on its own; Chilpa doesn't have to be installed. If you have it, your setup is simply there. **[User guide](docs/guide.md):** settings, music folders and servers, plugins, keys, problems. **[Roadmap](docs/roadmap.md):** what comes next.

Chiltuipa is an independent project, not part of Chilpa. Found a problem? [Open an issue here](https://github.com/chiltuipa/chiltuipa/issues).

![The home page of chiltuipa in the kitty terminal: shelves of covers one under the other, Discover, Recently played and Recently added, each tile with the title and the artist of the record, and the player bar with the playing track and its cover below](docs/chiltuipa-kitty-home.png)

![The album page of Elephant by The White Stripes in chiltuipa running in kitty: the track list with format and length on the left, the large cover on the right, and the player bar below showing "Ball and Biscuit" about a minute in with its format and the sound path.](docs/chiltuipa-kitty.png)

![The search page of chiltuipa in kitty for "stripes", with the groups Artists (The White Stripes first), Songs (five songs and "All songs (100)") and Albums (five records of the library), each row with the library sign, the Elephant cover on the right and the player bar below.](docs/chiltuipa-kitty-search.png)

![The home page of chiltuipa in kitty after ":theme red": the same shelves of covers with the headings, the tab and the progress line in red, and the line at the bottom saying "Theme: red".](docs/chiltuipa-kitty-theme-red.png)

*An album page, a search and the red theme in kitty. Terminals without a picture protocol draw the cover with coloured characters.*

The name is Chilpa with a tui inside.

A terminal frontend with vi keys ([all keys](#keys)) for [Chilpa](https://github.com/vicrodh/chilpa), a music player under the MIT licence. It is built on Chilpa's `chilpa-api` crate and on nothing else of Chilpa's. The Chilpa copyright line and licence text are kept in `LICENSE`.

- `chiltuipa/`: the crate. It belongs in Chilpa's workspace as `crates/chiltuipa`.
- `patches/`: the whole change to Chilpa: one line in the workspace's member list, and the lock file (the lock part is generated: `.github/scripts/drop-in-lock.sh --write`).
- `packaging/`: the recipes for the .deb, .rpm and Flatpak, and the script that builds them.

## Install

**One page for every system, always the newest release: <https://chiltuipa.github.io/chiltuipa/install/>.** Pick your system there; each block has the lines to copy. The same list, system by system, is in [docs/install.md](docs/install.md).

Fedora 44 and 45 (x86_64 only) use the COPR repository, which has every release, so `sudo dnf update` keeps chiltuipa current:

    sudo dnf copr enable aclater/chiltuipa
    sudo dnf install chiltuipa

Every other system has a package of its own, made for it, from the [latest release](https://github.com/chiltuipa/chiltuipa/releases/latest) (download the file and `SHA256SUMS`, then `sha256sum --ignore-missing -c SHA256SUMS`):

| System | File | Install |
| --- | --- | --- |
| Debian 12, 13, Ubuntu 24.04, Linux Mint 22 | `chiltuipa_VERSION-1_amd64.deb` | `sudo apt install ./FILE` |
| Ubuntu 22.04, Linux Mint 21 | `chiltuipa_VERSION-1_ubuntu22.04_amd64.deb` | `sudo apt install ./FILE` |
| RHEL, AlmaLinux, Rocky 10 | `chiltuipa-VERSION-1.generic.x86_64.rpm` | `sudo dnf install ./FILE` |
| RHEL, AlmaLinux, Rocky 9 | `chiltuipa-VERSION-1.rhel9.x86_64.rpm` | `sudo dnf install ./FILE` |
| openSUSE Leap, Tumbleweed | `chiltuipa-VERSION-1.generic.x86_64.rpm` | `sudo zypper install --allow-unsigned-rpm ./FILE` |
| Arch Linux, Manjaro | `chiltuipa-bin-VERSION-1-x86_64.pkg.tar.zst` | `sudo pacman -U ./FILE` |

The two packages for Ubuntu 22.04 and RHEL 9 bring a SQLite (and, on Ubuntu 22.04, a PipeWire client library) of their own, because the system's is too old; they sit in `/usr/lib/chiltuipa`, are used by chiltuipa only, and replace nothing of the system. They get security fixes with our releases, not with the system's updates. Which systems were tried, and which only share a base, is in [docs/install.md](docs/install.md).

If nothing above fits: an AppImage, a Flatpak file and a plain archive are on the release page and the install page, at the very end ("If nothing above fits").

The archive and the other files are on the same page and in [docs/install.md](docs/install.md); how each is built and what it needs is below and in [releasing](docs/releasing.md#the-oldest-system). All are x86_64 only.

If you have an earlier version, the update replaces it: `sudo dnf update` or the same `install` command. **Read "[Update](docs/guide.md#update)" in the guide first if you also use the desktop Chilpa:** 0.3.0 works on Chilpa 0.1.6's library (version 72), which raises your library once, with a copy kept; update Chilpa and chiltuipa together.

The package is called `chiltuipa` and the program `chiltuipa`. It owns no file of the Chilpa packages and does not conflict with them.

The Flatpak is started with `flatpak run io.github.chiltuipa.Chiltuipa`. It has its own profile (`~/.var/app/io.github.chiltuipa.Chiltuipa`), separate from an installed desktop Chilpa, so it does not share the library, queue or settings with it. The rpm and deb use Chilpa's own profile (below).

### The AppImage

`chiltuipa-0.4.0-x86_64.AppImage` is one file, about 28 MB, for any x86_64 Linux with glibc 2.34 or newer. It is the same program as the deb and the archive, plus what differs between systems:

- **It starts in the terminal you call it from** (`./chiltuipa-0.4.0-x86_64.AppImage`, with the arguments you give it), and its menu entry has `Terminal=true`. It does not put a menu entry in your menu by itself; AppImageLauncher or Gear Lever can.
- **Without FUSE** (a container, a system without `fusermount`): `./chiltuipa-0.4.0-x86_64.AppImage --appimage-extract-and-run`, or set `APPIMAGE_EXTRACT_AND_RUN=1`. It unpacks to a temporary folder for each start.
- **Sound is your system's**: ALSA, PulseAudio and PipeWire client libraries, and D-Bus, are taken from the system, because they talk to its sound server. If one is missing, the AppImage says which and how to install it for your system (exit status 127) and does not start. A system whose PipeWire is older than 0.3.50 (Ubuntu 22.04, Mint 21) uses the PipeWire client library in the image; **SQLite** is always the image's own (3.55: RHEL 9 and Ubuntu 22.04 have 3.34 and 3.37, too old), and **OpenSSL 3** is used only when the system has none.
- **Plugins** that run as separate programs use the system's `/usr/bin/bwrap` (package `bubblewrap`), as everywhere else; the image does not carry a sandbox of its own. Without `bubblewrap`, or on a system that forbids user namespaces, those plugins do not start; the rest works.
- **Update**: the file knows where its newer versions are (GitHub releases, zsync). `appimageupdatetool chiltuipa-0.4.0-x86_64.AppImage` or AppImageUpdate downloads only the changed parts. Release candidates are not offered.
- **Remove**: delete the file. Your library and settings are kept (see the guide).

### The plain archive

`chiltuipa-0.3.0-x86_64-linux.tar.gz` holds the program, this README, the licence texts and a `share` folder with the manual page, completions, menu entry, icons and appstream data (the AUR package copies them). It is built on AlmaLinux 9 (the same file as in the deb), so it needs glibc 2.34 or newer (RHEL, AlmaLinux and Rocky 9 and 10, Debian 12 and 13, Ubuntu 24.04, openSUSE Leap 15.6 and Tumbleweed, Arch), PipeWire 0.3.50 or newer, and these libraries (sonames): `libssl.so.3` and `libcrypto.so.3` (OpenSSL 3), `libpulse.so.0`, `libpulse-simple.so.0`, `libpipewire-0.3.so.0`, `libasound.so.2`, `libdbus-1.so.3`, `libsqlite3.so.0` and `libgcc_s.so.1`. The packages that hold them: Fedora 45 `sudo dnf install alsa-lib dbus-libs pipewire-libs pulseaudio-libs sqlite-libs openssl3-libs`; Fedora 44, RHEL, AlmaLinux and Rocky `sudo dnf install alsa-lib dbus-libs pipewire-libs pulseaudio-libs sqlite-libs openssl-libs`; Debian 12 and Ubuntu 22.04 `sudo apt install libasound2 libdbus-1-3 libpipewire-0.3-0 libpulse0 libsqlite3-0 libssl3`; Debian 13 and Ubuntu 24.04 the same with `libasound2t64`, `libpipewire-0.3-0t64` and `libssl3t64`; openSUSE `sudo zypper install libasound2 libdbus-1-3 libpipewire-0_3-0 libpulse0 libsqlite3-0 libopenssl3`; Arch `sudo pacman -S alsa-lib dbus libpipewire libpulse sqlite openssl-3` (Arch's `openssl` is version 4). **Ubuntu 22.04 and Linux Mint 21 have PipeWire 0.3.48**, which lacks `pw_stream_get_time_n`: the archive stops with `undefined symbol`, and the deb refuses to install. Use the Flatpak or the AppImage there. RHEL, AlmaLinux and Rocky 9 have SQLite 3.34: the program starts but shows an empty library, so use the AppImage there. Which systems it was tried on is in [releasing](docs/releasing.md#the-oldest-system).

Flatpak permissions, each with its reason:

| Permission | Why |
| --- | --- |
| `--socket=pulseaudio` | sound through the session's PulseAudio-compatible socket |
| `--filesystem=xdg-run/pipewire-0:ro` | PipeWire's own socket, which Chilpa's PipeWire output connects to |
| `--device=all` | the sound cards in `/dev/snd` for the direct ALSA output; this also allows the graphics device nodes, which a terminal program does not use |
| `--share=network` | music servers, radio and the streaming plugins are reached over the network |
| `--own-name=org.freedesktop.ReserveDevice1.*` | Chilpa's exclusive mode asks the session bus for the sound card's reservation name |
| `--filesystem=xdg-music:ro` | the music folder, read only; other folders need an override such as `flatpak override --user --filesystem=/path/to/folder:ro io.github.chiltuipa.Chiltuipa` |

No home directory. Besides Flatpak's defaults, the only session bus name is the sound card reservation. The network permission and the reservation name are the ones Chilpa's own Flatpak has (Chilpa notes that Flathub refuses the reservation name, so a build for Flathub would leave that one out); its window, display, Discord and tray permissions are left out.

## Use

    chiltuipa --add ~/Music      once, to add a folder
    chiltuipa

### Keys

**chiltuipa uses vi keys by default.** If you chose another keymap in Chilpa, that one is used.

| Key | What it does |
| --- | --- |
| `j` / `k`, `Down` / `Up` | down / up in a list |
| `PageDown` / `PageUp`, `Home` / `End` | a page down / up, to the top / the bottom |
| `gg` / `G` | to the top / to the bottom |
| `Ctrl+D` / `Ctrl+U` | half a page down / up |
| `Enter`, `Right`, `l` | open the album or artist, play the track |
| `h`, `Esc`, `Backspace`, `Left` | back |
| `Alt+Right`, `Ctrl+I` | forward in the history (Ctrl+I is Tab in a terminal without a keyboard protocol) |
| `Tab` / `Shift+Tab` | in a search, to the next / previous group |
| `gt` / `gT` | next / previous tab |
| `/` | search; `n` and `N` go to the next and previous result |
| `Space` | play or pause |
| `a`, `o`, `f` | for the marked track: add to the queue, menu, like |
| `*` then `0` to `5` | rate the track (0 or the same number again clears it; Esc cancels) |
| `R` | [Song Swarm](docs/guide.md#song-swarm): 25 songs that fit the one under the cursor, or the one that plays, each with the reason; on its page `X` gives another list and `W` saves it as a playlist |
| `q`, `z` | show the queue, full-screen view |
| `Alt+Up` / `Alt+Down`, `d`, `t`, `u` | in the queue: move the song, remove it, play it next, undo |
| `?` | all keys |
| `:` | command line |
| `:q`, `:quit`, `:q!`, `:qa`, `:wq`, `:x`, `ZZ`, `Ctrl+Q`, `Ctrl+C` twice | quit |
| `:tabclose` or `Ctrl+W` | close the tab |
| `:add ~/Music` | add a folder of music and read it |
| `:info` | page about the track and its album (may ask MusicBrainz over the network) |
| `:folders` or `T` | the folders of the library: look through them, play from them, add, read again, take out |
| `:servers` | add, sync, turn off and remove music servers |
| `:open PATH` or `:open LINK` | play files, a folder or a music link without adding them to the library (also `chiltuipa PATH` on the command line) |
| `:sleep 30`, `:sleep off` | stop playing after 30 minutes; take it back |
| `:loop a`, `:loop b`, `:loop off` | repeat a part of the track |
| `:infinite on`, `:infinite off`, `E` on the Song Swarm page | Chilpa's infinite play: it adds songs like the last one when the queue runs out |
| `:skipsilent on` | leave runs of silent filler tracks out of playback |
| `:keyline off` | hide the line with the keys at the bottom |
| `:mouse off` | leave the mouse to the terminal (`:mouse on` reads it again) |
| `:go settings`, `:outputs`, `:plugins`, `:lyrics` | the pages for the settings, the sound output, the plugins and the words of the song; `Esc` closes them |
| `:theme dark` | the colors of the window: `terminal`, `dark`, `light`, `high-contrast` or `none` |
| `:start albums` | the page the program opens on: `home` or `albums` |

**The mouse** ([#1](https://github.com/chiltuipa/chiltuipa/issues/1)): a click on a row puts the cursor there, a second click on it within 0.4 s opens it or plays it (like Enter), the wheel moves the list three rows a notch, a click on a tab opens it, a click on the progress line jumps there. On the settings, outputs and plugins pages a click selects a row, a second click is Enter and the wheel moves; a question is answered with the keys only. Right click, the cover grid, clicks on the lyrics and the buttons of the player are not done yet. Nothing is reachable by mouse only. While the mouse is on, the terminal does not select text as usual; hold Shift (most terminals) or turn the mouse off: `:mouse off` (kept for the next start), `--no-mouse` for one run, or `mouse = off` in `~/.config/chiltuipa/config`. `double_click = 250` in the same file sets the double-click time in milliseconds (100 to 1500). The mouse is switched on only while the window is open and is switched off again when it ends, on Ctrl+C, on SIGTERM, SIGHUP, a stop (SIGTSTP) and a panic.

### First steps

1. `chiltuipa --add ~/Music` once (Flatpak: `flatpak run io.github.chiltuipa.Chiltuipa --add ~/Music`). Or start it and type `:add ~/Music` and Enter.
2. `/` and a word to search; `Enter` opens a result; `Enter` on a track plays it.
3. `Esc` goes back, `Space` pauses, `:q` quits.

### Options

`chiltuipa --probe` says what the terminal can show, `--art cells` or `--art off` overrides it, and `NO_COLOR` is respected. Chilpa's messages go to `$XDG_STATE_HOME/chiltuipa/chiltuipa.log` (`~/.local/state/chiltuipa/chiltuipa.log` by default; `$XDG_RUNTIME_DIR` when there is no home).

The rpm and deb version uses Chilpa's own data folder in place, so it shows the same music, queue and resume places as an installed desktop Chilpa, and both can run at the same time. Only the settings are its own copy (tabs, keys, scans, output, language, album order, last folder). Limits: the media keys and the media widget go to the program that started last; if both save the queue, the one that saves last wins; if both renew the same sign-in in the same second, a service may ask you to sign in again.

## What it does, and what is missing

It plays, searches, queues and shows covers on your own library and on music servers, beside desktop Chilpa on the same library. Stars can be set, cleared and seen on a track. Playlists can be made, filled, played and deleted (`:playlists`), and those of your servers are listed and played beside them. The program opens on a home page and has pages for the settings (`:go settings`), the sound output (`:outputs`), the plugins (`:plugins`), the music servers (`:servers`), the folders (`:folders`), the lyrics (`:lyrics`) and everything about a track (`:info`). `R` makes a playlist of songs that fit one song, each with its reason (Song Swarm). `:open` plays a file, a folder or a link without adding it, there is a sleep timer and a loop for a part of a track, and `man chiltuipa` and Tab completion exist.

**New in 0.3.0:** it works on Chilpa 0.1.6's library (version 72); Song Swarm; the servers, folders and track information pages; playlists of servers and plugins; `:open` and files given on the command line; the sleep timer and the loop; a manual page and completions; runs of silent filler tracks folded on a record's page; compilations of a music server found without a limit on the size of the library; Chilpa's own blacklist is respected everywhere music starts. The full list is in the [changelog](CHANGELOG.md).

Genres and years as pages, translations, Ban Hammer, running in the background and the rest are not there yet; see the [known limits](docs/known-limits.md) for the whole list and the [roadmap](docs/roadmap.md) for what comes next.

## Made for everybody

Chiltuipa is built to be usable without seeing colours, with the keyboard alone and with a screen reader, as part of every feature and not as an extra at the end. It is tested with Orca; WCAG 2.1 AA (which also covers Section 508) is the measure where it fits a terminal.

- **Today:** everything works from the keyboard alone, in three sets of keys, and without any colour (`NO_COLOR`), which a test checks.
- **With a screen reader:** when the desktop reports a running screen reader, chiltuipa turns on its screen reader mode by itself. Lines, bars and pictures are left out, and the row you are on, the end of a list, messages, errors, play, pause and the volume are said as whole sentences, with the arrow keys as well as with `j` and `k`. Over ssh or on a text console, start it with `chiltuipa --screen-reader on`. More in the [guide](docs/guide.md#with-a-screen-reader).

A machine test runs a real screen reader, Orca, on every page and checks what is spoken ([`docs/screen-reader-bench.md`](docs/screen-reader-bench.md)). What is known to be missing is in the [known limits](docs/known-limits.md#screen-readers).

Only Orca in one terminal (VTE) was tried; braille displays and other screen readers were not. Do you use a screen reader? Say what gets in your way [in the accessibility issue](https://github.com/chiltuipa/chiltuipa/issues/26).

## Built the way Chilpa is built

Chiltuipa is developed by Chilpa's own rules for structure, style, tests and texts. **The rule is that whatever is added drops into Chilpa as it is:** what a feature does lives in a crate of its own without any terminal code, uses the same dependencies, and reaches the engine only through `chilpa-api`; the terminal part stays separate.

Code that does not fit into Chilpa without rework is a bug, and [is reported](https://github.com/chiltuipa/chiltuipa/issues?q=label%3Adrop-in) like any other. Today most of the code is still one crate with its own terminal dependencies, so this describes where the project is going, not where it is. The code is MIT, as Chilpa's is.

The rules are in [docs/CONVENTIONS.md](docs/CONVENTIONS.md). The places where the code differs are listed in [docs/conventions-deviations.md](docs/conventions-deviations.md) and tracked as issues with the `drop-in` label.

## How it is tested

- **Sound:** compared bit for bit with the source file where nothing may change, and measured with [audioproof](https://github.com/dsd-toolbox/audioproof) where the engine calculates (DSD to PCM, the volume below 100 %). A worse figure fails the check (not a required check yet).
- **Packages:** each is installed, used and removed on a fresh Fedora, Debian and Ubuntu before it is published.
- **Interface:** tested in a real pseudo-terminal, with a real screen reader (Orca) in a container (run by hand so far), and every crate of ours is built and tested again inside Chilpa's own workspace.
- **Every change** goes through a pull request and merges only when the required checks are green and two independent review agents have approved that exact commit.
- What each check proves and what it does not is in [TESTING.md](TESTING.md); the full list per risk is in [docs/test-plan.md](docs/test-plan.md).

Chiltuipa is built with AI agents; [MODELS.md](MODELS.md) lists which model did what.

## What still needs testing

- Most sound cards. It has played on one laptop with Fedora through PipeWire (shared with other programs). Exclusive output, external converters (DACs) and native DSD are untested; the packages' own tests play to Chilpa's file output and compare it with the source file.
- Large libraries, beyond first use with one. The tests use a small synthetic library.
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

Against Chilpa commit `67dfb086`, the one pinned in `setup.sh`:

    ./setup.sh /path/to/a/chilpa/clone
    cd /path/to/a/chilpa/clone && cargo build --release -p chiltuipa

Qt is not needed. The tests are `cargo test --locked` (or `cargo test --release -p chiltuipa` inside a Chilpa clone); they need `tmux`, make their own library and play to a file.

To build all three packages from a clean clone of this repository, with podman and nothing else installed on the host:

    packaging/build.sh

The deb and the archive are built on AlmaLinux 9 so that their glibc (2.34) is the oldest of the systems they have to run on. The Flatpak build fetches the Rust crates at build time, as `Cargo.lock` names them. `packaging/proof/prove.sh` is the install, run and remove check used for the release.

## Licences

`LICENSE` is the MIT text with the Chilpa copyright line. Every package also carries Chilpa's licence and the licences of the Rust crates linked into the program (`THIRD-PARTY-LICENSES.txt`).
