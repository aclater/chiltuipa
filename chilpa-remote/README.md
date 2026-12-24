# chilpa-remote

The control protocol of the player process ([#38](https://github.com/aclater/chiltuipa/issues/38)):
the messages a window and a player send each other, how they are cut into frames, the limits on
what a peer may send and the rule for which versions work together. Pure data and bytes: no
terminal and no Chilpa. The state model comes in a later change; the Unix socket transport and the
per-client writer threads are in this crate.


- **Needs:** `serde`, `serde_json`, `base64` and, on Unix, `libc`, all in Chilpa's lock. Nothing from Chilpa.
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
- **Transport (`unix`, Unix only):** `$XDG_RUNTIME_DIR/chiltuipa/<profile>/player.sock`. Directories
  0700, socket 0600, the peer's uid checked on every accept (`SO_PEERCRED`, `getpeereid`). A
  directory that is a symlink, not a directory, foreign or open to group or others is refused and
  left as it is. `Listener::bind` takes proof that the profile lock is held (`HoldsProfileLock`),
  binds `player.sock.<pid>`, sets the mode and renames it into place, so a client sees no socket, the
  old dead one or the finished new one; sockets a crash left behind are removed. `connect` and
  `connect_retry` are the window's side. Without `XDG_RUNTIME_DIR` or with a path past the
  `sockaddr_un` limit there is no transport (`TransportError`, no paths in it).
- **Writers (`writer`):** one thread per client. The command loop only queues (256 frames, never
  waits); the thread encodes, writes with a timeout, and builds snapshots from a function the caller
  gives, called on that thread, in chunks of at most 1000 entries. A full queue is replaced by a
  fresh snapshot, and changes the snapshot already holds are not written again. A window that leaves
  in the middle of a snapshot ends only its own thread.
- **Not here:** the state model (a later change), the handshake, the lock itself and the player.
- **Transport tests:** `tests/unix.rs` (modes, refusals, stale sockets, the peer check, a socket seen
  only whole, 8 windows at once for 100 rounds; `CHILPA_REMOTE_RACE_ROUNDS` changes the rounds) and
  `tests/writer.rs`. Fuzz: `remote_stream` and `remote_socket_path`.
