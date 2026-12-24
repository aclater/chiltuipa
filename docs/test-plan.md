# Test plan

What can go wrong, which test shows it, where that test runs, and whether it exists. Only
`exists` rows run today. A `planned` row is not a gate: nothing in it runs, and nothing may be
said to be checked by it. The state of each is updated in the pull request that changes it.

States: `exists` (runs now), `partial` (runs, but covers less than the risk), `planned` (not
written or not running).

| Risk | Test | Where it runs | State |
| --- | --- | --- | --- |
| Logic errors in the window state, lists, search, queue, command line | `tests/views.rs` and `tests/editions.rs` drive `app.rs`; it has no unit tests of its own (unit tests are in `ui`, `art`, `term`, `cells`, `keys`, `scale`, `editions`, `config`) | `cargo test --locked` | exists |
| A page draws wrongly: album page, search, queue, help, small windows, no colours | `tests/views.rs`: renders views to a buffer and checks them | `cargo test --locked` | exists |
| A key does the wrong thing in one of the three keymaps | `tests/keys.rs` | `cargo test --locked` | exists |
| Cover resizing darkens or distorts | `tests/scaling.rs` | `cargo test --locked` | exists |
| Several editions in one folder play songs twice | `tests/editions.rs` | `cargo test --locked` | exists |
| The whole program fails in a real terminal, or plays the wrong thing | `tests/end_to_end.rs`: the program in a `tmux` pane, keys in, screen out, plays to Chilpa's file output; the played samples are compared with the file | `cargo test --locked` (needs `tmux`) | exists |
| Lint, documentation, minimum Rust version, dependency advisories, licences and sources | clippy, rustdoc, `cargo deny`, workflow linters | CI on every pull request | runs in `ci.yml`; also daily |
| Tests pass only on x86-64 | The same tests on ARM | CI | runs in `ci.yml` and `sound.yml` (x86-64 and ARM64) |
| Odd input from outside is handled: tag text, file names, key sequences, pasted text, terminal replies, cover pictures | Property tests | CI | planned |
| A crash or hang from damaged or hostile input: tags, covers, terminal replies, server answers | Fuzzing of every parser and decoder this crate runs on outside input | CI, short on pull requests and long on a schedule | planned |
| Memory errors and undefined behaviour | Sanitizers (address, leak, undefined behaviour, thread) and Miri on the code that has `unsafe` or no external calls | CI, scheduled | planned |
| Tests that pass without checking anything | Mutation testing of the library | scheduled | planned |
| Leaks and slow growth in long use | Soak: hours of playing and key input, memory and threads counted | before a release | planned |
| Slowness or memory with a large library | A library of 100,000 tracks: start, scroll, search, queue | before a release | planned |
| A terminal draws wrongly or reads keys differently | A matrix of terminals (kitty, xterm, VTE, iTerm2, WezTerm, tmux, a Linux console) with a recorded result for each | before a release; by hand today, as the README's Covers table | partial: three terminals seen working by hand; the rest not tried |
| The terminal is left in raw mode or the alternate screen | Exit by quit command, signal, panic and killed child, then check the terminal's state | CI | planned |
| A damaged library, an unreadable folder, a removed music file during play | `tests/library_safety.rs` (needs `sqlite3`): the real facade (the `headless` example) is killed with SIGKILL at random moments of a scan; the profile must pass `PRAGMA integrity_check`, read, and a new scan must complete | CI, `sound.yml` (10 kills; `CHILTUIPA_KILL_RUNS` raises it) | partial: the kill during a scan is covered; an unreadable folder, a removed music file during play and a power cut or full disk are not |
| The sound path changes the samples | `tests/sound_path.rs`: FLAC 16/44.1, 24/96, 24/192 and a gapless pair, written by the test, played to the file output and compared byte for byte with the samples; DSD (DSF) is a conversion to PCM, so it is checked for its announced path, exact length, determinism and silence of an idle stream, not for identity. Also the packaging proof for the first seconds of a track on each package | CI, `sound.yml` (x86-64 and ARM64); packages by `packaging/proof/prove.sh` | partial: not covered are WAV, MP3, Opus, other FLAC encodings, more than two channels, native DSD and DoP, and any real sound device |
| A package does not install, run or remove cleanly | Install, run, remove and upgrade proofs on fresh Fedora, Debian and Ubuntu; the Flatpak; the plain archive | `packaging/proof/prove.sh` and `prove-flatpak.sh`, run by hand before a release | partial: exist as scripts, not yet a CI gate ([releasing](releasing.md)) |
| A music file is written to | `tests/library_safety.rs` (needs `sqlite3`): SHA-256 of every music file and the list of files and folders before and after a scan, a second scan and a play session (play, seek, pause, next, queue changes, stop); nothing may change or be added | CI, `sound.yml` (x86-64 and ARM64) | exists for those actions; not a read-only copy, and tag editing (not in this frontend) is not tried |
| Tag text carries terminal escape sequences | A test that feeds tags with escape sequences and checks the bytes written to the terminal | CI | partial: a unit test of `ui::fit` (`ui.rs`) shows the escape byte is dropped; no test of the bytes written to the terminal, none for the paste filter (`app.rs`), none for bidirectional overrides, which are not removed |

## Not covered

- Most sound cards. The program has played on one laptop through PipeWire. Exclusive output,
  external converters (DACs) and native DSD are untested; the tests play to a file.
- Anything but x86_64 for the packages. ARM64 runs the same tests as x86-64 in
  CI; the packages are x86_64 only.
- Music servers and plugins (the streaming services Chilpa can use). The tests use a synthetic
  local library; no server is contacted.
- Libraries of 100,000 tracks and more, until the large-library row above exists.
- The mouse (not implemented, [#1](https://github.com/aclater/chiltuipa/issues/1)).
- Accessibility with screen readers and braille displays.
- Chilpa itself. Its faults are Chilpa's; this plan covers the frontend and the packages.
