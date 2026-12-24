# Test plan

What can go wrong, which test shows it, where that test runs, and whether it exists. Only
`exists` rows run today. A `planned` row is not a gate: nothing in it runs, and nothing may be
said to be checked by it. The state of each is updated in the pull request that changes it.

States: `exists` (runs now), `partial` (runs, but covers less than the risk), `planned` (not
written or not running).

| Risk | Test | Where it runs | State |
| --- | --- | --- | --- |
| Two programs on Chilpa's data folder: a write log beside a link, a library of another version, a second chiltuipa | `overlay` unit tests (links, settings, gate for older, newer, empty, cut and version-0 libraries with unchanged bytes, the profile lock with a killed holder) and `tests/overlay.rs`; the two-program bench (kills, integrity, ratings, queue, locks, schema refusal and `--upgrade-library`, which ends with "Start chiltuipa again.") is run by hand with the real desktop Chilpa and is not in CI | CI (unit tests); bench by hand | partial |
| Logic errors in the window state, lists, search, queue, command line | `tests/views.rs`, `tests/state.rs` and `tests/editions.rs` drive `app/`; it has no unit tests of its own (unit tests are in `ui`, `art`, `term`, `cells`, `keys`, `scale`, `editions`, `config`) | `cargo test --locked` | exists |
| A page draws wrongly: album page, search, queue, help, small windows, no colours | `tests/views.rs`: renders views to a buffer and checks them | `cargo test --locked` | exists |
| A key does the wrong thing in one of the three keymaps | `tests/keys.rs` | `cargo test --locked` | exists |
| Cover resizing darkens or distorts | `tests/scaling.rs` | `cargo test --locked` | exists |
| One record in several folders is one list entry; records of one name stay apart on its page | `tests/samename.rs`, `tests/wholedisc.rs`, `copies::tests` | `cargo test --locked` | exists |
| One album shown as several, a copy chosen wrongly, an album merged with another, a track lost or shown twice | `chilpa-copies`: unit tests of the spelling and ranking rules, fixtures of tag mess, property tests (input order, each track once, no merge, no split), and a 100,000-track test in three shapes with a time bound | `cargo test -p chilpa-copies --locked` | exists |
| Several copies of a record (also in one folder) play songs twice | `tests/editions.rs`, `tests/copies.rs` | `cargo test --locked` | exists |
| The whole program fails in a real terminal, or plays the wrong thing | `tests/end_to_end.rs`: the program in a `tmux` pane, keys in, screen out, plays to Chilpa's file output; the played samples are compared with the file | `cargo test --locked` (needs `tmux`) | exists |
| A pause from a headset or a broken output ends playback and nobody sees why, or the program restarts in a loop | `chilpa-resume` unit tests and the generated-sequence test `tests/sequences.rs` (no two automatic starts under 10 s apart, none after a pause or stop); the real-session harness (MPRIS pause on a private bus, a sink removed during play) comes with the terminal change | `cargo test --locked` | exists (rules); harness planned |
| Lint, documentation, minimum Rust version, dependency advisories, licences and sources | clippy, rustdoc, `cargo deny`, workflow linters | CI on every pull request | runs in `ci.yml`; also daily |
| Tests pass only on x86-64 | The same tests on ARM | CI | not covered: no ARM runner; all builds and tests are x86-64 (more systems: #29) |
| Odd input from outside is handled: tag text, file names, key sequences, pasted text, terminal replies, cover pictures | Property tests | CI | planned |
| A crash or hang from damaged or hostile input: tags, covers, terminal replies, server answers | Fuzzing of every parser and decoder this crate runs on outside input | CI, short on pull requests and long on a schedule | planned |
| Memory errors and undefined behaviour | Sanitizers (address, leak, undefined behaviour, thread) and Miri on the code that has `unsafe` or no external calls | CI, scheduled | planned |
| Tests that pass without checking anything | Mutation testing of the library | scheduled | planned |
| Leaks and slow growth in long use | Soak: hours of playing and key input, memory and threads counted | before a release | planned |
| Slowness or memory with a large library | A library of 100,000 tracks: start, scroll, search, queue | before a release | planned |
| A terminal draws wrongly or reads keys differently | A matrix of terminals (kitty, xterm, VTE, iTerm2, WezTerm, tmux, a Linux console) with a recorded result for each | before a release; by hand today, as the README's Covers table | partial: three terminals seen working by hand; the rest not tried |
| A screen reader says nothing, or garbage, for a page or a key | `tests/screen_reader/run.sh`: Orca, speech-dispatcher writing to a file, a VTE terminal and AT-SPI in a rootless container; keys by `xdotool`, the spoken text and the terminal caret asserted for library, album, search, queue, help, command line, errors, settings and play ([screen-reader-bench.md](screen-reader-bench.md)) | `screen-reader.yml`, nightly (not yet run on GitHub); by hand with `tests/screen_reader/run.sh` | partial: runs locally; known bugs ([#99](https://github.com/aclater/chiltuipa/issues/99), partly fixed, to [#103](https://github.com/aclater/chiltuipa/issues/103)) are marked and expected to fail |
| Contrast, colour-only meaning, motion | Contrast of the theme colours; a check that nothing is told by colour alone | CI | planned |
| Braille displays, other screen readers (NVDA, VoiceOver) | Not tried | by hand | planned |
| The terminal is left in raw mode or the alternate screen | Exit by quit command, signal, panic and killed child, then check the terminal's state | CI | planned |
| A damaged library, an unreadable folder, a removed music file during play | Library-damage checks | CI | planned |
| The sound path changes the samples | Bit-identical proof of the first seconds of a track against the source file, on every package | release install proofs, and a CI test | partial: done by the packaging proof for the packages, not a gate on every change |
| DSD played as PCM is calculated badly: more noise, distortion or aliasing, less dynamic range, a level off | [audioproof](https://github.com/dsd-toolbox/audioproof) measures DSD64 to PCM through Chilpa's file output (`chiltuipa/examples/sound_device.rs`, no sound card) and `audioproof gate` compares it with the [stored limits](../tools/sound/limits/dsd64.json); a worse figure fails | [`audioproof.yml`](https://github.com/aclater/chiltuipa/actions/workflows/audioproof.yml): on a pull request that changes the sound path, the engine's pin, the limits or the job; every night and before a release the full set | exists (not a required check yet). Level: 6 dB below full scale, as the engine is built; the test protects that it does not change unnoticed. Measures the calculation, not a DAC or loudspeakers |
| The volume below 100 % changes the level wrongly, adds noise or distortion | audioproof `pcm-stage` at 50 %, 23 % (10 % in the full set), compared with the [stored limits](../tools/sound/limits/volume.json) (gain against the curve percent cubed) by `tools/sound/measure.sh`; 100 % stays in the bit-for-bit test | the same workflow | partial: Ringing, group delay and filter corners are not limited (audioproof reads them through noise). Equaliser, sample-rate changes, ReplayGain and surround are planned ([#113](https://github.com/aclater/chiltuipa/issues/113)) |
| A package does not install, run or remove cleanly | Install, run, remove and upgrade proofs on fresh Fedora, Debian and Ubuntu; the Flatpak; the plain archive | `packaging/proof/prove.sh` and `prove-flatpak.sh`, run by hand before a release | partial: exist as scripts, not yet a CI gate ([releasing](releasing.md)) |
| A music file is written to | A check that a run over a read-only copy of a library changes nothing | CI | planned |
| Tag text carries terminal escape sequences | A test that feeds tags with escape sequences and checks the bytes written to the terminal | CI | partial: a unit test of `ui::fit` (`ui.rs`) shows the escape byte is dropped; no test of the bytes written to the terminal, none for the paste filter (`app.rs`), none for bidirectional overrides, which are not removed |
| A message the player and a window send each other is read wrongly, a hostile peer makes the reader allocate or recurse without bound, or a newer peer's addition breaks an older one | `chilpa-remote`: round-trip and cutting properties, each limit both ways, unknown fields, commands and changes, golden files of protocol 1.0, a 50 000-entry snapshot, and three fuzz targets (`remote_frame`, `remote_message`, `remote_cover`) | `cargo test -p chilpa-remote --locked`; `cd chilpa-remote/fuzz && cargo +nightly fuzz run remote_message` | exists (messages and frames; state model and socket planned) |
| Tag text carries terminal escape sequences | A test that feeds tags with escape sequences and checks the bytes written to the terminal | CI | partial: a unit test of `ui::fit` (`ui.rs`) shows the escape byte is dropped; no test of the bytes written to the terminal, none for the paste filter (`app/input.rs`), none for bidirectional overrides, which are not removed |
| The roadmap says a feature is not done when it is, or the other way round | `roadmap-check.sh`, with its own tests on saved examples (`.github/scripts/tests/`) | CI on every pull request (job `roadmap line ticked`) | exists, for a pull request that closes a roadmap issue |
| A release leaves out a merged feature, ticks a line whose issue is open, or misses the "since" text | `roadmap-release.sh` before publishing | the tag workflow | planned (script written, not yet called) |
| The lock screen or the media widget names Chilpa, or a media command does the wrong thing | `tests/media.rs` (names, command mapping, covers as percent-encoded local paths only, text with no control characters, the wiring against a recorder, and that `main` does not call `start_services` outside the upgrade run) and the private-bus test of `chilpa-media` (needs `dbus-daemon`; installed by `.github/scripts/install-deps.sh`) | `ci.yml` test job | exists; the real lock screen is not tested |

## Not covered

- Most sound cards. The program has played on one laptop through PipeWire. Exclusive output,
  external converters (DACs) and native DSD are untested; the tests play to a file.
- Anything but x86-64: CI, the tests and the packages are x86-64 only; ARM is a later wish (#29).
- Music servers and plugins (the streaming services Chilpa can use). The tests use a synthetic
  local library; no server is contacted.
- Libraries of 100,000 tracks and more, until the large-library row above exists.
- The mouse (not implemented, [#1](https://github.com/aclater/chiltuipa/issues/1)).
- Braille displays, and screen readers other than Orca (see the screen reader rows above).
- Chilpa itself. Its faults are Chilpa's; this plan covers the frontend and the packages.
