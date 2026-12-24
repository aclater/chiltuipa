# Releasing

What a release is, and how it is made. There are two ways, and this page says which one is used:

- **The release workflow** (`.github/workflows/release.yml`, on a tag): builds the four packages,
  proves each in fresh containers, checks the roadmap, and publishes. The way to use for a release
  once a release candidate has gone through it; until then the by-hand way below is the one used. A dry run happens on pull
  requests that change it, so a failure there is the workflow's and not the release's.
- **By hand, as `v0.1.0-demo.3` was made** (the fallback, kept working): `packaging/build.sh` builds
  the rpm, deb and Flatpak on one machine in podman, `packaging/prove.sh` and `prove-flatpak.sh`
  prove them, and the files go on a GitHub prerelease with `gh release create`. Every script of
  the workflow also works from a shell, so nothing is lost if the workflow fails.

Besides, `preview.yml` builds the same packages after every green merge to main and puts them
under fixed names on the one rolling prerelease `preview`; it is for testing the newest main, not a
release.

## Steps

1. **Version.** The crate version (`chiltuipa/Cargo.toml`) is set, the README's install table and
   `CHANGELOG.md` name it, and `Unreleased` becomes the new version with a date. The tag must say
   the crate version: the workflow stops if it does not.
2. **Candidate.** A tag `vX.Y.Z-rc.N` on a commit of `main` builds and proves everything and
   publishes a prerelease. A demo tag `vX.Y.Z-demo.N` does the same and needs no candidate (a
   demo is a prerelease anyway); its packages are `X.Y.Z-(N-1)`, as the first demos were.
3. **Release.** The final tag `vX.Y.Z` is the same commit as the latest candidate except for the
   version lines. The workflow stops unless a candidate was published and `rc-gate.sh` finds
   nothing else changed (every changed line has to name the version, `-rc`, `Unreleased` or a
   date), so what was proved is what ships.
4. **Publish.** Last, in one job, after everything else passed: the files, `SHA256SUMS`, the
   SBOM and the text go on a draft release, which is published when all files are on it; the
   published files are then downloaded and checked against `SHA256SUMS`. A tag that has a release
   is never changed.

## What is built

| File | For |
| --- | --- |
| `chiltuipa-X.Y.Z-N.x86_64.rpm` | Fedora |
| `chiltuipa_X.Y.Z-N_amd64.deb` | Debian, Ubuntu (built on Ubuntu 24.04 so its glibc is the oldest it must run on) |
| `io.github.aclater.Chiltuipa-X.Y.Z.x86_64.flatpak` | Any distribution with Flatpak |
| `chiltuipa-X.Y.Z-x86_64-linux.tar.gz` | Any Linux with a new enough glibc |
| `chiltuipa.cdx.json` | The list of every crate in the build (SBOM, CycloneDX), made by `cargo cyclonedx` from the tree that is built |
| `SHA256SUMS` | Checksums of all the files above |

x86_64 only today. Every package carries Chilpa's licence and the licences of the Rust crates
linked in (`THIRD-PARTY-LICENSES.txt`). The preview has the same files under fixed names
(`chiltuipa-x86_64.rpm` and so on) and its versions are `X.Y.Z^DATE.COUNT.gSHA` (rpm) and
`X.Y.Z+gitDATE.COUNT.gSHA-1` (deb): above `0.1.0-2`, below the next real `0.1.1`, `0.2.0` or `1.0.0`
(a real `0.1.0-N` would sort below the previews, which `prove-versions.sh` checks and says).

## Checks before publishing

All of them run in the release workflow, before the publishing job.

| Check | Where |
| --- | --- |
| The tag is `vX.Y.Z`, `-rc.N` or `-demo.N` and names the crate version | job `setup` |
| A final tag: a published candidate exists, and the commit differs from it in version lines only | job `setup`, `rc-gate.sh` (tested in `tests/rc-gate-test.sh`) |
| The roadmap is ticked with the code, and says since which version | job `roadmap`, `roadmap-release.sh` |
| `cargo test`, clippy, `cargo deny` and the other checks green on the tagged commit | the checks of `main`, counted in the text of the release |
| Install, run and remove of each package on a fresh system: it starts, `--version` shows the commit, it plays through Chilpa's engine to a file, the samples equal the source file's, and removal leaves nothing behind (`packaging/proof/prove.sh`, `prove-flatpak.sh`): rpm on Fedora 45; deb and archive on Debian 13 and Ubuntu 24.04; archive on Fedora 45; Flatpak on Fedora 45 | jobs `prove`, `flatpak` |
| Checksums of every file, and the downloaded release against them | job `publish` |
| Build provenance attestation of every file (`gh attestation verify FILE --repo aclater/chiltuipa`) | job `publish` |
| SBOM | job `sbom` |
| Deep tests (soak, 100,000-track library, terminals matrix) | planned: `nightly.yml` is written elsewhere and is not on main; when it has a `workflow_call` the release job `publish` needs it ([test-plan.md](test-plan.md)) |

### "Tested before release"

The text of every release has this block. `tested-collect.sh` reads GitHub's records of the
commit (the jobs of every workflow run on it, the release run, the merged pull requests since the
previous release with their comments, the logs of the test jobs) and `tested-block.sh` counts:
jobs and how many passed, machine hours (the sum of job durations), core hours set aside (duration
times the cores of the runner, from the table in the script), the longest continuous run, tests
passed (parsed from the `cargo test` logs), the systems the install proofs ran on, and the reviews
recorded on the pull requests (comments `Security review of <sha>` and `General review of <sha>`
and how many asked for changes). Nothing is typed or estimated: a figure that cannot be read is
left out. `tests/tested-block-test.sh` checks the script on saved records.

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
