type: Changed
Search words (#308): `album`, `artist`, `song`, `playlist` work at the end of the line too (`wyclef jean artist`); the kind asked for stands first, its best row is the top result, and what the line finds nothing of (the word "artist" matching "Various Artists") is left out. Small words (in, the, of, a, and) that are in the name and not typed, or typed and not in the name, cost nothing. Of two artists that fit equally the one with more in the library goes first. A music server is shown by the name the listener gave it, else by its product ("Navidrome"), never by its address, on the search row, the album page and the queue. A title that begins with such a word ("Album of the Year", "Artist Unknown") is still found by its name.
order: 65
risk: The wrong row is the top result, a title that begins with a keyword is no longer found, or a server of the listener shows under a wrong name
test: `chilpa-rank/tests/search_words.rs` (table of 28 lines and four more tests), `found.rs` compose test, `source_sign.rs` unit test, the existing `search_*` tests
where: `cargo test --locked`
state: exists
