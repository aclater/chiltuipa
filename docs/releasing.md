# Releasing

What a release is, and how it is made. Where a step has no workflow yet, it says so: today the
packages are built and proved by hand with `packaging/build.sh` and the proof scripts, and
published as GitHub prereleases. Everything marked planned is not done by anything.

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

## Fedora: COPR

The rpm for Fedora is built from source in COPR (`aclater/chiltuipa`, chroots `fedora-44-x86_64` and
`fedora-45-x86_64`, package type SCM, build method `make_srpm`, committish `main`, spec `packaging/rpm/chiltuipa.spec`; `.copr/Makefile` makes
the source rpm). Nothing but a commit of `main` is built:

- After `ci` has passed on a push to `main`, `.github/workflows/copr.yml` calls the COPR webhook
  (secret `COPR_WEBHOOK` in the environment `copr`, which only `main` and `v*` tags may use) with
  the commit that passed. The workflow refuses a commit that is not in `main`.
- A build of `main` has the version `B^YYYYMMDD.N.gSHA-1`: `B` is the last release tag reachable
  from the commit (`0.1.0`, the demo package, while there is none), `N` the number of commits, so
  every merge sorts above the one before and below the next release.
- A tag `vX.Y.Z` is built as the release `X.Y.Z-1`. The workflow refuses a tag whose commit has no successful `ci` run on `main`. `.copr/srpm.sh` refuses a tag that is not above `0.1.0` or that differs
  from the version in `chiltuipa/Cargo.toml`, so the release commit sets that version first.
- A build takes 16 to 26 minutes (cargo-about and the program are built in the COPR builder, the chroots in parallel).
