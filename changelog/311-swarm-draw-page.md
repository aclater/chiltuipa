type: Changed
Song Swarm gives another list each time you start it from the same song, and each list still fits: it is drawn from the best 100 to 150 songs by weight, none worth less than before. What the last swarms had steps back for some days, the ones from the same song most (kept in `swarm-recent.json` beside the other state, owner only, at most 40 lists of 21 days). One or two songs you never played come in with "Never played" as the reason; the first song is a close one. `X` and `:swarm again` draw again; the endless Song Swarm of `--swarm` and `:play` draws every list. `:swarm keep` (as `:swarm save`) keeps the list as a playlist. A Song Swarm whose first list was all blocked now starts the player with the next one (#311).
order: 64
risk: A list fits worse than before, the same list comes again at once, or the file of recent swarms grows or is readable by others
test: `chiltuipa/tests/mix.rs` (every start is a new draw, the lists fit, blacklist, kept similar artists), `app/mix_recent.rs` unit tests (days, bounds, 0600, junk), `chilpa-mix/tests/draw.rs`
where: `cargo test --locked -p chiltuipa --test mix`
state: exists
