# Releasing

What a release is, and how it is made. Where a step has no workflow yet, it says so: today the
packages are built and proved by hand with `packaging/build.sh` and the proof scripts, and
published as GitHub prereleases. Everything marked planned is not done by anything.

## Steps

1. **Version.** The crate version and the package versions (`packaging/`) are set, the README's
   install table and `CHANGELOG.md` name it, and `Unreleased` becomes the new version with a date.
2. **Candidate.** An annotated tag `vX.Y.Z-rc.N` on a commit of `main` builds a candidate: the
   rpm, deb, Flatpak and plain archive, and the checks below. (planned: a tag workflow; today
   `packaging/build.sh` builds all three packages on one machine, in podman.)
3. **Release.** After the candidate passes everything, the release is the same commit with a tag
   `vX.Y.Z`. Only the version lines differ from the candidate, so what was proved is what ships.
   (planned)
4. **Publish.** The packages, the archive and `SHA256SUMS` go on the GitHub release.

## What is built

| File | For |
| --- | --- |
| `chiltuipa-X.Y.Z-N.x86_64.rpm` | Fedora |
| `chiltuipa_X.Y.Z-N_amd64.deb` | Debian, Ubuntu (built on Ubuntu 24.04 so its glibc is the oldest it must run on) |
| `io.github.aclater.Chiltuipa-X.Y.Z.x86_64.flatpak` | Any distribution with Flatpak |
| `chiltuipa-X.Y.Z-x86_64-linux.tar.gz` | Any Linux with a new enough glibc |
| `SHA256SUMS` | Checksums of all of the above |

x86_64 only today. Every package carries Chilpa's licence and the licences of the Rust crates
linked in (`THIRD-PARTY-LICENSES.txt`).

## Checks before publishing

| Check | State |
| --- | --- |
| `cargo test --locked`, clippy and `cargo deny` green on the tagged commit | exists once the CI workflow is merged ([#34](https://github.com/aclater/chiltuipa/pull/34)) |
| Install, run and remove proof of each package on a fresh Fedora, Debian and Ubuntu: it starts, plays through Chilpa's engine to a file, the samples equal the source file's, and removal leaves nothing behind (`packaging/proof/prove.sh`, `prove-flatpak.sh`) | exists as scripts, run by hand; planned as a gate of the tag workflow |
| Checksums: `SHA256SUMS` written from the files that are uploaded | by hand; planned in the workflow |
| Build provenance attestations for each file | planned |
| SBOM (list of every crate and its licence) published with the release | planned |
| Test plan rows for a release (soak, 100,000-track library, terminals matrix) | planned ([test-plan.md](test-plan.md)) |

The release notes say what was proved on which system, and say plainly what was not.

## After the release

- Update the install links in the README to the new tag.
- Open an issue for anything the proofs showed that is not fixed yet.
- A fix is a new version; a published tag is never changed.
