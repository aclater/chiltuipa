# Changelog

All notable changes are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); the project uses
[semantic versioning](https://semver.org/). Versions before 1.0 may change anything.

## [Unreleased]

### Added

- `chilpa-sonos`, part 1: finding Sonos speakers (SSDP), reading their descriptions and SOAP replies, with limits and tests against a simulated speaker (#47).
- `chilpa-sonos`, part 2: rooms, groups and stereo pairs, join and leave, volume and mute of a player and of a group (#47).

- Contributing guide, security policy, architecture, test plan, release and dependency
  documents, and pull request and issue templates.
- A roadmap (`docs/roadmap.md`), kept up with every feature.
- Playing from streaming plugins such as Qobuz and Spotify (#33); on the main branch, not yet in a release.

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

### Changed

- Renamed from `chilpa-tui` to `chiltuipa`. The rpm and deb replace the earlier package.
- README says what the program does and how it is tested.

### Fixed

- Packaging proof and recipe fixes found while building the first packages: rpm licence files,
  stripped binary, the Flatpak build inside a container.
