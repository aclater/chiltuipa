type: Added
The crate `chilpa-mix` can draw a Song Swarm instead of taking the best list: from the 100 to 150 songs that fit best, by weight, none worth less than the least of the best list; what the last swarms had steps back for some days (the ones from the same song most); one or two songs never played come in with "Never played" as the reason; the first song is a close one; the rules on artists, albums, versions and blocked artists apply after the draw. The caller gives the seed of the dice and the list of recent songs, so the crate still has no clock and no input or output. One more source of nearness (a song's sound) can be given from outside (#311).
order: 63
risk: A drawn list has songs that fit worse than before, the same list comes twice, or a blocked artist or too many songs of one artist get in
test: `chilpa-mix/tests/draw.rs` (same seed same list, twenty seeds differ, floor, rules, step back, never played, first song, small library, nearness, property test), `chilpa-mix/tests/properties.rs`
where: `cargo test -p chilpa-mix --locked`
state: exists
