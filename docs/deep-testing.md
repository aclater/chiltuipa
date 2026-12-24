# Deep testing

What takes input from outside, and what looks at it.

| Input | Where it enters | Property tests | Fuzz target |
| --- | --- | --- | --- |
| Text from tags, names, plugins, servers | `ui::fit`, the command line, every `Line` | `deep_pure`, `deep_app` | `ui_text`, `command_line` |
| Terminal answers | `term::read_answers` (via `term::read_terminal_answers`), `term::shapes` | `deep_pure` | `terminal_answers` |
| Keys | `keys::to_qt`, `same_byte`, `plain_terminal_sends`, `App::key` | `deep_pure`, `deep_app` | `keys`, `command_line` |
| Arguments | the program (`main.rs`) | `deep_cli` | none (a process per input) |
| `:` command line | `App::key`, `App::paste` | `deep_app` | `command_line` |
| Config file | `Config::parse` | `deep_pure` | `config` |
| Covers | `art::make`, `art::fitted`, `scale`, `cells` | `deep_pure`, `deep_app` | `picture`, `cover` |
| Files of a folder | `editions::split` | `deep_pure` | `editions` |

The tests use public functions only. The one hook added to the source is
`term::read_terminal_answers`, which makes the private answer parser reachable.

- `deep.yml` (every pull request): property tests at the default case count,
  60 s of every fuzz target, cargo-mutants on the changed lines (informational).
- `nightly.yml` (daily, by hand, and `workflow_call` for the release): property
  tests at `PROPTEST_CASES` (20000), 30 minutes of every fuzz target with its corpus
  kept, AddressSanitizer with LeakSanitizer, ThreadSanitizer, Miri on the pure
  modules, cargo-mutants on the whole crate in 8 shards with the surviving mutants
  counted in the run summary.

Locally: `cargo test -p chiltuipa --test deep_pure`; fuzzing needs a nightly and
`cargo install cargo-fuzz`, then `cd fuzz && cargo run --release --bin make_seeds &&
cargo fuzz run keys`. The seeds in `fuzz/corpus` are written by `make_seeds.rs`.

## Faults kept as ignored tests

Tests that show a fault in the code are `#[ignore = "fault: ..."]` and fail when run
with `--ignored`; `deep.yml` checks that they still fail, so a fix has to remove the
`#[ignore]`. `ui::fit` drops what `char::is_control` calls a control and nothing else,
and counts characters, not graphemes; see the pull request for the inputs.

## Miri

Miri runs the unit tests of `scale`, `cells` (not the 80x160 dither test), `editions`,
`keys`, `config`, `term::tests` and `ui::tests`, and `tests/deep_pure.rs` at 4 cases.
The rest calls the facade (a C and system-library engine), libc, threads or
processes, which Miri cannot run; those tests run natively and under the sanitizers.
