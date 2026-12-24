# Screen reader bench

A machine test of what a screen reader says while chiltuipa is used. It is the first test for [#26](https://github.com/chiltuipa/chiltuipa/issues/26) ("readable with a screen reader in the terminal"). It lives in `tests/screen_reader/` and is not part of `cargo test`.

## What it is

One rootless podman container (Fedora 45, no network) holding:

- Xvfb, a virtual display;
- a session D-Bus and the AT-SPI bus (`at-spi2-core`);
- xfce4-terminal, a VTE terminal, running chiltuipa with a small library (`--art off`; `BENCH_ART=auto` shows the cover mosaic);
- Orca 51 as the screen reader;
- speech-dispatcher with its `generic` module set to append every utterance to `/run/bench/speech.log`, so what would be spoken is a text file, and nothing needs a sound card.

`xdotool` sends real key events to the terminal. After each key the driver waits until the speech log is quiet, takes what was added, and checks it. The terminal's own accessibility tree is read with `busctl` calls to `org.a11y.atspi` (the text caret and the line it is on), which is where a screen reader's cursor follows the program's cursor. Orca's key echo is turned off so only the program's output is judged. No Python is in our code (Orca itself is Python, in the container).

Files: `run.sh` (host entry, builds the image, runs everything, writes `report.md`), `session.sh` (starts the stack in the container), `lib.sh` (keys, waiting, assertions), `scenarios.sh` (the checks), `conf/` (speech-dispatcher), `Containerfile`.

## Run it

    tests/screen_reader/run.sh

It builds chiltuipa in the builder image from `container/Containerfile`, or uses `CHILTUIPA_BIN` (a binary built on Fedora 45) with `CHILTUIPA_LIBRARY_BIN` (the `library` example). The report is `target/screen-reader/report.md`; the raw speech is `speech.log` next to it. About six minutes on a busy machine. The nightly job is `.github/workflows/screen-reader.yml`.

A check marked `BUG=#N` in `scenarios.sh` is a known bug that is expected to fail. If it starts to pass the run fails, so the marker is removed with the fix. Any other failure fails the run.

A marker written `BUG=~#N` means "observed only": the result is written to the report but never fails the run. It is used for what Orca says where the result is not yet stable: after `j` and `k` (Orca does not speak a caret move that follows a letter key), at the end of a list, and on the album, search and queue pages, where the cursor is not yet checked (#102). Up and Down on the album list are hard checks since the cursor is placed on the selected row (#99).

## What it checks

For the Albums list, an album page, search, the queue, help, the command line, errors, the settings page, tabs and playing: the page title is spoken; the selected row is spoken after each key; the terminal cursor is on that row; errors are spoken and are whole sentences; no drawing characters or the words a reader says for them ("characters", "box"); nothing is said when nothing is pressed.

## Result recorded in an earlier run on 24 December (Orca 51, speech-dispatcher 0.12, VTE 0.84); not rerun since the cursor fix

Worked in that run:

- Orca runs stably in the container for runs of several minutes and speaks the whole screen into the log.
- Down on the album list said the selected row, with the cursor on it (recorded in an earlier run).
- Page titles are spoken for album, queue, help and settings pages.
- Errors for an unknown command, a refused setting and a missing folder are spoken, as sentences.
- Adding to the queue is confirmed in words ("Added to the queue").
- A playing track says nothing without a key (no chatter from the clock).

Does not work (issues):

| Problem | Issue |
| --- | --- |
| `j`, `k` and Down at the end of a list say nothing (Up and Down on the album list are spoken; the cursor sits on the selected row) | [#99](https://github.com/chiltuipa/chiltuipa/issues/99) |
| Rules, progress bars and mosaics are spoken as "100 ─ characters", "14 ━ characters╸73 ─ characters" | [#100](https://github.com/chiltuipa/chiltuipa/issues/100) |
| The active tab is not named; a tab change does not say the tab | [#101](https://github.com/chiltuipa/chiltuipa/issues/101) |
| Whether the cursor is on the selected row on the queue, album and search pages is not yet checked | [#102](https://github.com/chiltuipa/chiltuipa/issues/102) |
| Error text with an operating system code, words split in pieces, the status line repeated on every key, play and pause not said in words | [#103](https://github.com/chiltuipa/chiltuipa/issues/103) |

## What it proves, and what it does not

It proves that, with Orca 51 in a VTE terminal, the checks above pass or fail as listed, and it keeps the passing ones from breaking. It does not cover: other screen readers (NVDA, VoiceOver, Narrator) or other terminals; braille; the sound of the speech, only its text; real people (a blind user may find problems a script cannot, and the other way round); contrast and colour-only meaning (the active-tab finding is one case; no automatic contrast check yet); the Flatpak; and the cover mosaic beyond showing that it is read as noise. Whether Orca's choice to speak only after arrow keys (not `j`, `k`) is what a user wants is a design question for [#99](https://github.com/chiltuipa/chiltuipa/issues/99).
