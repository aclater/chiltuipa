type: Fixed
With strict bans on, a song of a streaming service by a banned artist no longer starts in the background player: it is asked in the window before it is sent (play, queue, play next, a song of a record's page), what is left out is said in the usual sentence, and Enter on a banned song starts nothing and leaves what plays. A record or a playlist of a service opens on its page while there are bans, where each song is asked. The window's player wrapper now forwards services songs to the player, which it did not before.
order: 63
risk: A banned artist is heard, or a service song that is allowed is refused
test: `tests/headless_services.rs` (banned song: Enter, queue, next, record, page), `tests/player_process.rs`
where: `cargo test --locked`
state: exists
