type: Added
The menu of a row (`o`) has "Song Swarm" below "Play now": on a song, a record, an artist or a playlist; the key stands beside every entry that has one, so the menu teaches the keys (a screen reader reads the name, then the key). "Keep as playlist" is in the menu while a Song Swarm page is open or an endless one plays (#314).
order: 65
risk: An entry is missing or does nothing, the key beside it is wrong after the listener rebinds it, or a screen reader reads the menu worse
test: `chiltuipa/tests/mix.rs` (the menu of a song: entry, keys, keep), `chiltuipa/tests/row_menu.rs`
where: `cargo test --locked -p chiltuipa --test row_menu --test mix`
state: exists
