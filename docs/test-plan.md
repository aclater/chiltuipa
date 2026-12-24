# Test plan

What can go wrong, which test shows it, where that test runs, and whether it exists. Only
`exists` rows run today. A `planned` row is not a gate: nothing in it runs, and nothing may be
said to be checked by it. The state of each is updated in the pull request that changes it.

States: `exists` (runs now), `partial` (runs, but covers less than the risk), `planned` (not
written or not running).

| Risk | Test | Where it runs | State |
| --- | --- | --- | --- |
| Logic errors in the window state, lists, search, queue, command line | Unit tests in `chiltuipa/src` | `cargo test --locked` | exists |
| A page draws wrongly: album page, search, queue, help, small windows, no colours | `tests/views.rs`: renders views to a buffer and checks them | `cargo test --locked` | exists |
| A key does the wrong thing in one of the three keymaps | `tests/keys.rs` | `cargo test --locked` | exists |
| Cover resizing darkens or distorts | `tests/scaling.rs` | `cargo test --locked` | exists |
| Several editions in one folder play songs twice | `tests/editions.rs` | `cargo test --locked` | exists |
| The whole program fails in a real terminal, or plays the wrong thing | `tests/end_to_end.rs`: the program in a `tmux` pane, keys in, screen out, plays to Chilpa's file output; the played samples are compared with the file | `cargo test --locked` (needs `tmux`) | exists |
| Lint, documentation, minimum Rust version, dependency advisories, licences and sources | clippy, rustdoc, `cargo deny`, workflow linters | CI on every pull request | exists once the CI workflow is merged ([#34](https://github.com/aclater/chiltuipa/pull/34)); until then, by hand |
| Tests pass only on x86-64 | The same tests on ARM | CI | exists once #34 is merged |
| Odd input from outside is handled: tag text, file names, key sequences, pasted text, terminal replies, cover pictures | Property tests | CI | planned |
| A crash or hang from damaged or hostile input: tags, covers, terminal replies, server answers | Fuzzing of every parser and decoder this crate runs on outside input | CI, short on pull requests and long on a schedule | planned |
| Memory errors and undefined behaviour | Sanitizers (address, leak, undefined behaviour, thread) and Miri on the code that has `unsafe` or no external calls | CI, scheduled | planned |
| Tests that pass without checking anything | Mutation testing of the library | scheduled | planned |
| Leaks and slow growth in long use | Soak: hours of playing and key input, memory and threads counted | before a release | planned |
| Slowness or memory with a large library | A library of 100,000 tracks: start, scroll, search, queue | before a release | planned |
| A terminal draws wrongly or reads keys differently | A matrix of terminals (kitty, xterm, VTE, iTerm2, WezTerm, tmux, a Linux console) with a recorded result for each | before a release; by hand today, as the README's Covers table | partial: three terminals seen working by hand; the rest not tried |
| The terminal is left in raw mode or the alternate screen | Exit by quit command, signal, panic and killed child, then check the terminal's state | CI | planned |
| A damaged library, an unreadable folder, a removed music file during play | Library-damage checks | CI | planned |
| The sound path changes the samples | Bit-identical proof of the first seconds of a track against the source file, on every package | release install proofs, and a CI test | partial: done by the packaging proof for the packages, not a gate on every change |
| A package does not install, run or remove cleanly | Install, run, remove and upgrade proofs on fresh Fedora, Debian and Ubuntu; the Flatpak; the plain archive | `packaging/proof/prove.sh` and `prove-flatpak.sh`, run by hand before a release | partial: exist as scripts, not yet a CI gate ([releasing](releasing.md)) |
| A music file is written to | A check that a run over a read-only copy of a library changes nothing | CI | planned |
| Tag text carries terminal escape sequences | A test that feeds tags with escape sequences and checks the bytes written to the terminal | CI | planned (the code strips control characters; no test of its own yet) |

## Not covered

- Most sound cards. The program has played on one laptop through PipeWire. Exclusive output,
  external converters (DACs) and native DSD are untested; the tests play to a file.
- Anything but x86_64 for the packages. ARM runs the unit and end-to-end tests only, once the CI
  workflow is merged.
- Music servers and plugins (the streaming services Chilpa can use). The tests use a synthetic
  local library; no server is contacted.
- Libraries of 100,000 tracks and more, until the large-library row above exists.
- The mouse (not implemented, [#1](https://github.com/aclater/chiltuipa/issues/1)).
- Accessibility with screen readers and braille displays.
- Chilpa itself. Its faults are Chilpa's; this plan covers the frontend and the packages.
