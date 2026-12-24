# Releasing

What a release is, and how it is made. Where a step has no workflow yet, it says so: today the
packages are built and proved by hand with `packaging/build.sh` and the proof scripts, and
published as GitHub prereleases. Everything marked planned is not done by anything.

## Version numbers

Every build has the version `0.1.N`, and the rpm and the deb are `0.1.N-1`. N is the number of
commits in the history of the commit that is built (`git rev-list --count HEAD`), so it rises with
every change on main, and one commit has one version everywhere: the COPR rpm, the release page and
the preview. The date and the commit are not in the version; `chiltuipa --version` prints
`chiltuipa 0.1.N (1a2b3c4d)` with the short commit, and the commit is in the package text.

`packaging/version.sh` is the only place that makes the number; `.copr/srpm.sh`, `build.sh`, the
proof scripts and the workflows read it. A release is the build of the commit that is tagged
`v0.1.N` (annotated, on a green commit of main that all packages were built from); the release page is
called "Chiltuipa 0.1.N" and says which demo or release it is. Later releases are `0.2.0` and so on:
change `BASE` in `version.sh`, and `0.2.N` sorts above every `0.1.N`.

The order is proved with the package managers themselves (`packaging/prove-versions.sh`): in Fedora
`0.1.0-2` < `0.1.0^20261224.150.gfa78d967-1` (the first COPR builds) < `0.1.171-1` < `0.1.200-1` < `0.2.0-1`, the same
without the caret in Debian and Ubuntu, and a real `dnf upgrade` from the demo 3 package and from a
COPR build to the new one. Because the number is made from the commit that is tagged, files of the
repository cannot contain it: after a release, the README links, the CHANGELOG heading and the
roadmap's "since demo N" are changed to the number in a follow-up change.

## Steps

1. **Version.** The crate version and the package versions (`packaging/`) are set, the README's
   install table and `CHANGELOG.md` name it, and `Unreleased` becomes the new version with a date.
2. **Candidate.** An annotated tag `vX.Y.Z-rc.N` on a commit of `main` builds a candidate: the
   rpm, deb, Flatpak and plain archive, and the checks below. (planned: a tag workflow. Today
   `packaging/build.sh` builds the rpm, deb and Flatpak on one machine, in podman; the plain
   archive is made by `packaging/inside/deb.sh` in the same run as the deb.)
3. **Release.** After the candidate passes everything, the release is the same commit with a tag
   `vX.Y.Z`. Only the version lines differ from the candidate, so what was proved is what ships.
   (planned)
4. **Publish.** The packages, the archive and `SHA256SUMS` go on the GitHub release.
   Until the checksum gap in the checks below is closed, the archive has no entry in `SHA256SUMS`.

## What is built

| File | For |
| --- | --- |
| `chiltuipa-X.Y.Z-N.x86_64.rpm` | Fedora |
| `chiltuipa_X.Y.Z-N_amd64.deb` | Debian, Ubuntu (built on Ubuntu 24.04 so its glibc is the oldest it must run on) |
| `io.github.aclater.Chiltuipa-X.Y.Z.x86_64.flatpak` | Any distribution with Flatpak |
| `chiltuipa-X.Y.Z-x86_64-linux.tar.gz` | Any Linux with a new enough glibc |
| `SHA256SUMS` | Checksums of the rpm, deb and Flatpak (written by `build.sh`); not the archive, see the checks below |

x86_64 only today. Every package carries Chilpa's licence and the licences of the Rust crates
linked in (`THIRD-PARTY-LICENSES.txt`).

## Checks before publishing

| Check | State |
| --- | --- |
| `cargo test --locked`, clippy and `cargo deny` green on the tagged commit | runs in `ci.yml` |
| Install, run and remove proof of each package on a fresh Fedora, Debian and Ubuntu: it starts, plays through Chilpa's engine to a file, the samples equal the source file's, and removal leaves nothing behind (`packaging/proof/prove.sh`, `prove-flatpak.sh`) | exists as scripts, run by hand; planned as a gate of the tag workflow |
| Checksums: `SHA256SUMS` written from the files that are uploaded | partial: `build.sh` writes it from `*.rpm *.deb *.flatpak`, so the archive is missing from it (a gap); planned in the workflow |
| Build provenance attestations for each file | planned |
| SBOM (list of every crate and its licence) published with the release | planned |
| Test plan rows for a release (soak, 100,000-track library, terminals matrix) | planned ([test-plan.md](test-plan.md)) |

The release notes say what was proved on which system, and say plainly what was not.

## After the release

- Update the install links in the README to the new tag.
- Open an issue for anything the proofs showed that is not fixed yet.
- A fix is a new version; a published tag is never changed.
