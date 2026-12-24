# chilpa-remote

The control protocol of the player process (design: [#38](https://github.com/aclater/chiltuipa/issues/38)):
what a window and the player agree on, as plain data. No terminal, no Chilpa and no dependency;
a core crate that Chilpa could take as it is.

This part of the crate holds:

- **`State`**: the player's side. `State::apply(Op)` does one operation and returns an `Outcome`:
  the answer for the sender (`Ok`, `Stale` or `Err(code)`) and the `Event`s for everybody, each
  with a `seq` that counts up by exactly one.
- **`Mirror`**: a window's side. It takes `Update`s in order: one snapshot (`Begin`, `Chunk`s,
  `End`), then `Change`s. A gap, a repeat or a change that does not fit is an error; it then
  takes nothing but a new snapshot. It keeps the last good model to go on drawing.
- **`State::snapshot`**: an immutable copy, cut into chunks with `Snapshot::updates(n)`, so the
  player can build it on a client's own thread and a large queue never holds up the command loop.

## Stale ids

Every queue entry has an id that is never given out twice within one run. An operation that means
one entry names it, so the answer never depends on where the entry is now. An id that is gone,
or `Next { from }` for an entry that is no longer current, is `Stale`: nothing changes and no
`seq` is used. Two windows that press "next" at once skip one track, not two. The full list is in
the documentation of `state.rs`.

## Tests

- `tests/model.rs`: the stale-id cases one by one; generated runs of operations in which a
  mirror started from a snapshot taken at any point, given the changes after it, equals the
  state; a dropped or doubled change is always found and a new snapshot cures it; any updates at
  all into a mirror never panic (proptest).
- `fuzz/`: two cargo-fuzz targets (`remote_state`, `remote_updates`) over the same checks
  (`script.rs`), with seed inputs in `fuzz/corpus/`. Run: `cd chilpa-remote/fuzz && cargo +nightly fuzz run remote_state`.
  An input the fuzzer finds becomes a case in `seed_inputs`.

Messages on the wire, frames and the socket are other modules of this crate, in other pull
requests.
