order: 73
risk: The Song Swarm page shows a wrong or unreadable row, has no cursor on the selected row, redraws when idle, blocks a tick while the library is read, starts from the wrong song, takes keys under another page, saves a playlist in another order, or panics with no song or an empty library
test: `tests/mix.rs`, `tests/mix_empty.rs`: the user scenario on the test backend over made-up music in four styles (`R` on a song, a record, an artist and a playlist, `:swarm`, `X`, `W`, menu, rating, mouse, screen reader mode, the messages without a song); `tests/mix_tick.rs` (`--ignored`): the longest tick over about 96,000 rows
where: `cargo test -p chiltuipa --locked`; the screen reader bench has the page too
state: exists; songs of the last hours are not left out, because the facade does not give the time
