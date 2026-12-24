# chilpa-remote

The control protocol of the player process ([#38](https://github.com/aclater/chiltuipa/issues/38)):
the messages a window and a player send each other, how they are cut into frames, the limits on
what a peer may send and the rule for which versions work together. Pure data and bytes: no
terminal, no Chilpa and no sockets (a Unix socket transport and the state model come in later
changes).

- **Needs:** `serde`, `serde_json` and `base64`, all in Chilpa's lock. Nothing from Chilpa.
- **Wire:** a 4-byte little-endian length and then one UTF-8 JSON object with a `type` field.
  `encode_frame` and `write_frame` write, `read_frame` reads from a blocking reader, `FrameDecoder`
  takes bytes in any pieces.
- **Limits** (checked on the way out as well as in): frame 1 MiB, string 4 KiB, list 5 000 entries,
  nesting 8. A string under a key named `data_b64` (at any depth) may be as long as a 256 KiB cover piece in
  base64; a cover chunk message is then checked as a real piece. Objects hold 5 000 entries at most
  and keys 4 KiB. A prefix above the cap
  is refused before anything is allocated. `FrameDecoder::push` has no cap of its own: push small
  pieces and drain with `next_message` after each. After an error the caller closes that connection.
- **Versions:** `[major, minor]`. The same major works at the lower minor; another major is
  `Refused`. A reader ignores unknown fields, answers an unknown command with `unsupported` and
  skips an unknown change.
- **Provisional:** the envelope (`Hello`, `Welcome`, `Refused`, `Shutdown`), the version rule and
  the framing may still change until the player process ships in a release; see the crate docs.
- **No paths, no secrets:** nothing the player sends holds a path. `AddLocal` carries one from a
  window and is honoured on the local socket only.
- **Tests:** `tests/roundtrip.rs` (every message round-trips, any cutting of the bytes gives the same
  messages, any bytes are a message or an error), `tests/limits.rs` (each limit both ways, unknown
  tags), `tests/golden.rs` with the files in `tests/fixtures/v1`, and `tests/snapshot.rs` (50 000
  queue entries as a snapshot, with the time printed; run it with `--release -- --nocapture`).
- **Fuzz:** `fuzz/` (own workspace): `remote_frame`, `remote_message`, `remote_cover`, seeded from the
  fixtures. `cd chilpa-remote/fuzz && cargo +nightly fuzz run remote_message`.

## State model and mirror (`state`, `mirror`, `script`)

The player's side is `state::State`: `apply(Op)` does one operation and returns the answer for the
sender and the changes with their `seq`. A window's side is `mirror::Mirror`: one snapshot
(`Begin`, `Chunk`s, `End`), then changes in order. A gap, a repeat or a change that does not fit is an
error; the mirror then takes nothing but a new snapshot and keeps the last good model for drawing.
`State::snapshot` is an immutable copy, cut by `Snapshot::updates(n)`, so it can be built on a
client's own thread. The stale-id rules (a gone id, or `Next { from }` for an entry that is no
longer current, answers `Stale` and changes nothing) are written at the top of `state.rs`.

**The model types are not the wire types.** They have the same names in places (`Change`,
`QueueItem`, `Transport`, `At`, `CmdResult`) and live only under `chilpa_remote::state` and
`chilpa_remote::mirror`; nothing of them is re-exported at the crate root, where the wire types are.
The model holds what is needed to keep the state equal, the wire carries what a window draws. The
conversion (a later change, in the player host and the window's connection) is:

| Wire (`message`) | Model (`state`) |
| --- | --- |
| `QueueItem { id, track, title, artist, album, duration_ms }` | `QueueItem { id, track }` in the queue; the text fields go to `NowPlaying` for the current entry and are fetched by the window for the others. `track` is text on the wire and `u64` in the model: a track id that is not a number is refused as bad request |
| `Transport { playing, paused, position_ms, rate_milli }` | `Transport { mode, position_ms, rate_milli }`: `playing` is `Playing`, `paused` is `Paused`, neither is `Stopped` (both is refused) |
| `Volume { volume: u16 }` | `u8`, 0 to 100; more is refused |
| `At::{Next, Later, After { id }}` | the same three; `Unknown` is answered `unsupported` before the model sees it |
| `Message::SnapshotBegin`, `QueueChunk`, `SnapshotEnd`, `Change { seq, change }` | `mirror::Update::{Begin, Chunk, End, Change}`; the wire has `outputs`, which the mirror does not hold yet |
| `Change::Unknown` | skipped by the window, never given to the mirror |
| `CmdResult::{Ok, Stale}`, `Err { code, args }` | `state::CmdResult`; `ErrCode::{Empty, Invalid, TooMany, TooLong}` become `Code::BadRequest`, `QueueFull` becomes `Code::Busy` |

Tests: `tests/model.rs` (the stale-id cases; generated runs where a mirror started from a snapshot
at any point plus the changes after it equals the state; a dropped or doubled change is always found;
any updates never panic). Fuzz: `remote_state` and `remote_updates` over the same checks (`script.rs`),
seeds in `fuzz/corpus/`.
