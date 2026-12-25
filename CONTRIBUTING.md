# Contributing

Outside contributions are welcome: bug reports, fixes, features, documentation and test cases.
Chiltuipa is an independent project, not part of Chilpa. Faults in Chilpa itself go to
[Chilpa](https://github.com/vicrodh/chilpa).

## Reporting

- Using Chiltuipa: [docs/guide.md](docs/guide.md) is the user documentation.
- Bugs and requests: open a [GitHub issue](https://github.com/chiltuipa/chiltuipa/issues/new/choose).
  A bug report needs the system and package, the terminal and its size, and the output of
  `chiltuipa --probe`.
- Security problems: privately, as [SECURITY.md](SECURITY.md) says, never in a public issue.

## Changes

- One topic per pull request. A fix and a clean-up are two pull requests.
- Say in the pull request how AI was used, if it was: which tool or model, and for what. Code
  written with AI agents is welcome and is held to the same rules as any other. The project
  itself is built with AI agents, and [MODELS.md](MODELS.md) lists which model did what.
- Start from a user scenario: what someone sees or does, and what should happen. The pull
  request template asks for it, and for the tests that show it.
- Every change has tests, or says why it has none. [docs/test-plan.md](docs/test-plan.md) says
  what is tested today and what is only planned; a row is a file in `docs/test-plan.d/`, and
  `.github/scripts/test-plan.sh assemble` rewrites the table (never edit the table by hand).
- Update the README and the docs in the same pull request where the change needs it, and add a
  fragment `changelog/<number>-<slug>.md` (see [releasing](docs/releasing.md#changelog-fragments)) for
  what a user can notice. Do not edit `CHANGELOG.md` in a change.
- Every change gets two reviews, and both are recorded on the pull request: a security review
  (anything that reads from outside, the terminal, files, `unsafe`, dependencies) and a general
  review (correctness, tests, readability, docs).
- `main` is protected: changes arrive only through a pull request, and the required checks must
  be green on the pull request: `clippy + docs`, `test (x86-64)`,
  `minimum Rust version`, `cargo deny`, `workflow lint`, `pin agrees`, and the two review
  statuses `review/security` and `review/general`.

## Building

The repository root is a Cargo workspace with one member, `chiltuipa/`. Chilpa's `chilpa-api` is
a git dependency at a pinned commit ([docs/dependencies.md](docs/dependencies.md)); Cargo fetches
it, and Chilpa's own lock file is the start of `Cargo.lock`.

1. Install the system libraries the sound outputs are built against:
   `.github/scripts/install-deps.sh` (Ubuntu 24.04; on another system, install the same
   development packages by name).
2. `cargo build --locked`
3. `cargo test --locked`

The end-to-end test runs the program in a `tmux` pane, so `tmux` must be installed. The tests
make their own small library and play to a file; they need no sound card.

Before you push, also run what the CI runs:

    cargo clippy --locked --all-targets -- -D warnings
    RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps --document-private-items

Do not edit `Cargo.lock` by hand. If a change needs a new dependency, say why in the pull
request; every dependency is checked by `cargo deny`.

## Licence

The code is under the MIT licence ([LICENSE](LICENSE)). Unless you state otherwise, a
contribution you submit for inclusion is licensed the same way.
