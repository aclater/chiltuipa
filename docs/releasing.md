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

## The roadmap in step with the code

[roadmap.md](roadmap.md) is updated with every release, and `.github/scripts/roadmap-check.sh`
checks it, with no network, from files (tests: `.github/scripts/tests/roadmap-check-test.sh`, on
saved examples; the job `roadmap line ticked` runs them on every pull request).

- **On a pull request** (workflow `roadmap`, job `roadmap line ticked`): when the pull request body
  or one of its commits says `Closes #n` (or Fixes, Resolves) and issue n is on a roadmap line, that
  line must be ticked in the same change. The body is read from the event file, so no text of the
  pull request reaches a shell, and the job needs only read access. A pull request that closes no
  roadmap issue passes.
- **On every ticked line**: it must say `(since <version>)`.
- **For a release** (`.github/scripts/roadmap-release.sh VERSION PREVIOUS_TAG`, before anything is
  published): an issue on the roadmap that is closed needs its line ticked; a ticked line needs all
  its issues closed; an issue named in a `feat(...)` commit subject since the previous tag needs a
  roadmap line (a number that is a pull request, as squash merges write, is not an issue and is
  skipped); a line ticked since the previous tag must say `(since VERSION)`. The release stops and
  prints the lines that break a rule.
- **Release notes**: the lines ticked since the previous tag (the roadmap now against the roadmap
  of that tag) are written to `roadmap-notes.txt` for the release page.
- **Done**: when a section gets long, finished lines are moved by hand to the section "Done" at the
  end of the roadmap, keeping their "since" text. Nothing moves them automatically.

State: the pull request job and the script are in place; the tag workflow that calls
`roadmap-release.sh` is planned with the rest of the release workflow above.
