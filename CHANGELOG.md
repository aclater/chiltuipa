# Changelog

All notable changes are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); the project uses
[semantic versioning](https://semver.org/). Versions before 1.0 may change anything.

## [Unreleased]

### Changed

- The release check refuses a roadmap line that says "in review" or "next build", ticked or not, and a ticked line that names an open issue unless it is written "(part of [#N](link))".

## 0.1.217, demo 5 (2026-12-24)

Built from commit abb8bce6; the packages are on its [release page](https://github.com/aclater/chiltuipa/releases/tag/v0.1.217).

### Added

- CI job `drop-in` (advisory): our crates are copied into a clean Chilpa checkout at the pinned commit with `setup.sh`, built and tested there with Chilpa's own lints and `cargo deny` (only what our crates add), together and each crate alone. It runs on pushes to main, nightly, and on pull requests that touch the crates, patches or the job.
- `chilpa-remote`, the messages and frames of the control protocol of the player process (#38): JSON
  over length-prefixed frames, limits on frame, string, list and depth, the version rule, property
  tests and fuzz targets. The envelope is provisional until the player process ships. The state
  model and the mirror a window keeps (snapshot plus changes, stable item ids, stale answers, limits
  on every value a peer sends) are in the same crate, with property tests and two more fuzz targets.
  Nothing uses it yet (the socket and the player come in later changes).

### Fixed

- A compilation a music server splits into one album per artist (files with neither an album-artist nor a compilation tag) is one album again, "Various Artists", in the album list, on its page (all songs in order, Enter plays, queue and play-all take them all) and in a search (#117). It is joined only when the parts share title, year and folder, have different artists, and their song numbers fill the gaps; nothing is written to the library or the server. The lasting cure is the tags `ALBUMARTIST=Various Artists` and `COMPILATION=1`. A list that holds only some of the parts (a filter, the albums of one artist) shows them as they are.
- The desktop file and the Flatpak metainfo name the product "Chiltuipa", and the media widget and lock screen now show the name "Chiltuipa" with a capital C when the desktop file cannot be found; the bus name stays `chiltuipa`.

## 0.1.217, demo 5 (2026-12-24)

Built from commit abb8bce6; the packages are on its [release page](https://github.com/aclater/chiltuipa/releases/tag/v0.1.217).

### Added

- A check that the roadmap is ticked with the code: `roadmap-check.sh` on every pull request (job `roadmap line ticked`, not a required check yet) and `roadmap-release.sh` for a release, with tests on saved examples.
- The sound that is calculated is measured in CI with [audioproof](https://github.com/dsd-toolbox/audioproof), against stored limits: DSD64 to PCM, and the volume below 100 % (#113). It measures the calculation, not a DAC or loudspeakers.

### Fixed

- Playing a track row, or queueing with the queue key, from a music server first checks that the
  server accepts a connection (1.5 s limit, off the key loop). A server that does not is named by
  the label you gave it, with "check it and try again". Source and search-hit rows are not checked.
  Chilpa still marks a server that came back as available only at its once-a-minute check, so the
  first Enter right after an outage can still be skipped; #10 stays open.
- The cursor now sits on the selected row in lists, so a screen reader follows Up and Down on the album list (#99); it is also a visible cursor in terminals that show one. `j`, `k` and Down at the end of a list are still not spoken. A test with ratatui's test backend checks where the cursor is.

- The lock screen and the media widget say chiltuipa, not Chilpa ([#109](https://github.com/aclater/chiltuipa/issues/109)). The program starts its own media controls (`chilpa-media`, bus name `chiltuipa`, desktop entry `io.github.aclater.Chiltuipa`) and not Chilpa's. Chilpa's also kept the system awake while playing and could show a panel icon; the program no longer inhibits idle suspend while playing, and starts no tray icon and no portal. The rpm, deb and Flatpak install a desktop file and an icon under that desktop entry id (#125). The one run of `--upgrade-library` upgrades and ends; start chiltuipa again afterwards.

### Changed

- `app.rs` is now the `app/` module, one file for each part of the window; no change in behaviour.
- chiltuipa no longer asks Chilpa to show its window or to quit: both can run at the same time on
  Chilpa's own data folder, with settings of its own for tabs, keys and scans. An older Chilpa library is
  not upgraded unless `--upgrade-library` is given (it asks; Chilpa's own upgrade keeps a backup). A lock
  on the profile folder (a file lock, no session bus needed) replaces the check for a running Chilpa ([#56](https://github.com/aclater/chiltuipa/issues/56)).

## 0.1.176, demo 4 (2026-12-24)

Every build is now `0.1.N`, N the number of commits (see [releasing](docs/releasing.md)); demo 4 is the build of the commit tagged `v0.1.176`, on its release page. x86_64 only.

### Fixed

- After `:add FOLDER` has been read, the bar says "Finished reading FOLDER: N files read, M unchanged" and is
  drawn at once, instead of keeping "Reading FOLDER" until a key was pressed (found by a long-running
  session; no issue).
- The help showed the letter keys in capitals ("M" for Mute), and typing that capital ran another
  action (the mini player), which this program does not have. Letters are listed as a terminal sends
  them, and the three actions that do not exist here (sidebar, open link, mini player) are not listed.
- The log file is opened in a private folder of the user, without following a link planted
  in its place; with no such folder chiltuipa asks for `--log FILE` instead of using the
  temporary folder (#58). A log or folder left open to others by an earlier version is closed
  (0600 and 0700).
- The Flatpak could not reach a music server, radio or a streaming plugin because it had no
  network permission. It has the network and the sound card reservation name now ([#45](https://github.com/aclater/chiltuipa/issues/45)).
- Two or more `--add` options in one start add every folder, one after the other, not only the
  first (#44).

### Changed

- The log is now added to at each start and no longer replaced; there is no rotation, so delete it
  when it grows (#58).
- CI and packages are x86-64 only: the ARM64 test job and the aarch64 COPR build are dropped for now (ARM stays a later wish, #29).

### Added

- `chilpa-media`, a media control server (MPRIS) with a name, identity and desktop entry of its own,
  for the lock screen and media widget to show the program and not "Chilpa" (the crate and its test;
  using it in the program, the desktop file and the icon come next).
- `chilpa-resume`, the rules for saying who paused or ended playback and for starting again when
  the output broke (the rules only: showing the line in the window and starting the track again
  come in a later change) (#35).
- Contributing guide, security policy, architecture, test plan, release and dependency
  documents, and pull request and issue templates.
- One entry for the copies of a record across folders, nothing hidden: the album page shows each
  copy (#108). The core crate `chilpa-copies` has the written rule for the best copy; choosing a
  copy in the window is not done yet (part of #5, which stays open).
- Two discs of one album stay one copy, and a disc image beside its files is one copy (#84).
- A roadmap (`docs/roadmap.md`), kept up with every feature.
- Playing from streaming plugins such as Qobuz and Spotify (#33).

## 0.1.0 (demo)

The first prereleases, `v0.1.0-demo.2` and `v0.1.0-demo.3`, built on Chilpa 0.1.5 (commit
`13cd9b4b`). All packages are x86_64 only.

### Added

- A terminal frontend for Chilpa on `chilpa-api` alone: library, search, queue, playback, with
  vi keys by default and the keymap chosen in Chilpa if it is another.
- Album covers: kitty and iTerm2 protocols, sixel, and coloured characters (2x4, 2x2, 1x2) for
  terminals with no picture protocol. `--probe`, `--art cells` and `--art off`; `NO_COLOR` is
  respected.
- Packages: rpm (Fedora 45), deb (Debian 13, Ubuntu 24.04), Flatpak and a plain archive, with
  `SHA256SUMS` for the rpm, deb and Flatpak, and an install, run and remove check for each.
- `:add`, `--add` to add a music folder; arrow keys, quit commands, the key line (`:keyline off`)
  and `?` for all keys (demo 3).
- Records kept in one folder as several editions (a CD rip and a 24-bit copy) are told apart
  and not played twice.
- Copies of a record are told apart by their folder and by track and length: a set of discs
  in folders of their own is one copy, a disc image beside its files is one copy, two rips in
  one folder and format stay one record, as nothing says which song is whose (#5).
- A record the library keeps in several folders (a CD, a Japanese CD, an SACD and its image, a
  download) is one entry in the list (it says "5 folders") and in a search (without that note); its page shows
  the copies of every folder, one line each. A file as long as the whole disc is left out of the play-through of its copy and is a line of its own (#5, #88).

### Changed

- Renamed from `chilpa-tui` to `chiltuipa`. The rpm and deb replace the earlier package.
- README says what the program does and how it is tested.

### Fixed

- Packaging proof and recipe fixes found while building the first packages: rpm licence files,
  stripped binary, the Flatpak build inside a container.
