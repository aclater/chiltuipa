type: Fixed
A song of an artist you blocked a moment ago can no longer be the first one heard when you start a playlist, a theme of `:play` or a smart list at once: every list is looked at with the blacklist as it is now, before it is sent to the player (#280).
order: 62
risk: A list that should play is left out or a blocked artist is heard for a moment when a list starts right after a block
test: `tests/play_words_lists.rs` (a song of an artist blocked a moment ago is never sent to the player), `tests/ban*.rs`, `tests/blacklist*.rs`, `tests/play_words*.rs`
where: `cargo test --locked`
state: exists
