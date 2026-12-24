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
| Tests pass only on x86-64 | The same tests on ARM | CI | runs in `ci.yml` (x86-64 and ARM64) |
| Odd input from outside is handled: tag text, file names, key sequences, pasted text, terminal replies, cover pictures | Property tests | CI | planned |
| A crash or hang from damaged or hostile input: tags, covers, terminal replies, server answers | Fuzzing of every parser and decoder this crate runs on outside input | CI, short on pull requests and long on a schedule | planned |
| Memory errors and undefined behaviour | Sanitizers (address, leak, undefined behaviour, thread) and Miri on the code that has `unsafe` or no external calls | CI, scheduled | planned |
| Tests that pass without checking anything | Mutation testing of the library | scheduled | planned |
| Leaks and slow growth in long use | Soak: hours of playing and key input, memory and threads counted | before a release | planned |
| Slowness or memory with a large library | A library of 100,000 tracks: start, scroll, search, queue | before a release | planned |
| A terminal draws wrongly or reads keys differently | A matrix of terminals (kitty, xterm, VTE, iTerm2, WezTerm, tmux, a Linux console) with a recorded result for each | CI (`terminals.yml`) for the sizes, colors, ssh, tmux and the terminals the pretend terminal answers as; real xterm with sixel, VTE and kitty on a virtual display; foot with no keys | partial: sizes down to none, `NO_COLOR`, `TERM=dumb` and `linux`, tmux, ssh and `--probe` for kitty, xterm, foot and VTE as answered by a pretend terminal run in CI; xterm, VTE (xfce4-terminal), kitty and foot as real programs (the screen read back only in kitty); not tried: iTerm2, WezTerm, a real Linux console, a real GNOME Terminal, the same terminals on a Mac |
| The terminal is left in raw mode or the alternate screen | Exit by quit command, signal, panic and killed child, then check the terminal's state | CI (`terminals.yml`) | partial: quit, SIGTERM, SIGHUP, SIGINT and a panic (a build with the feature `terminal-tests`) are checked from the escape sequences and the termios of a pseudo-terminal, and in tmux and real terminals; stop and continue is checked to go on, and a stop leaves the alternate screen on (ignored test, a fault); SIGKILL cannot be handled and is not tested |
| A damaged library, an unreadable folder, a removed music file during play | Library-damage checks | CI | planned |
| The sound path changes the samples | Bit-identical proof of the first seconds of a track against the source file, on every package | release install proofs, and a CI test | partial: done by the packaging proof for the packages, not a gate on every change |
| A package does not install, run or remove cleanly | Install, run, remove and upgrade proofs on fresh Fedora, Debian and Ubuntu; the Flatpak; the plain archive | `packaging/proof/prove.sh` and `prove-flatpak.sh`, run by hand before a release | partial: exist as scripts, not yet a CI gate ([releasing](releasing.md)) |
| A music file is written to | A check that a run over a read-only copy of a library changes nothing | CI | planned |
| Tag text carries terminal escape sequences | A test that feeds tags with escape sequences and checks the bytes written to the terminal | CI (`terminals.yml`) | partial: folder names, tags and a paste with ESC, CSI, OSC 52, DCS, C1 controls, NUL and a very long name are browsed in a pseudo-terminal and the stream is parsed; bidirectional overrides are not removed (ignored test, a fault); names from a server or a plugin are not tested |

## Not covered

- Most sound cards. The program has played on one laptop through PipeWire. Exclusive output,
  external converters (DACs) and native DSD are untested; the tests play to a file.
- Anything but x86_64 for the packages. ARM64 runs the same `cargo test --locked` as x86-64 in
  CI; the packages are x86_64 only.
- Music servers and plugins (the streaming services Chilpa can use). The tests use a synthetic
  local library; no server is contacted.
- Libraries of 100,000 tracks and more, until the large-library row above exists.
- The mouse (not implemented, [#1](https://github.com/aclater/chiltuipa/issues/1)).
- Accessibility with screen readers and braille displays.
- Chilpa itself. Its faults are Chilpa's; this plan covers the frontend and the packages.
- Terminals not tried: iTerm2, WezTerm, a real Linux console (only `TERM=linux` on a pseudo-terminal), a real GNOME Terminal (VTE is tried through xfce4-terminal), Windows Terminal; a Mac.
- The program killed with SIGKILL or the machine going down: the terminal cannot be put back then, and nothing tests it.
- A stop by SIGTSTP leaves the alternate screen on until the program is continued, and after `fg` it does not read keys because raw mode is not set again (known faults, ignored tests). A real xterm that answers with sixel in its device attributes is shown characters, not sixel pictures (open: not yet explained, nothing asserts sixel there); `xterm-mono` is drawn in colors and bidirectional overrides in names reach the terminal (known faults, ignored tests).
- The screen of a real terminal is read back in kitty only; xterm, VTE and foot are checked by the modes they report after the run.
