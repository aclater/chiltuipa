type: Fixed
Discover no longer waits for ever: a job that makes or checks the list and takes longer than 20 seconds is given up and the query thread is started anew; a list being made gets one second try on the new thread (records never played, read off the window's loop); when that is late too, or after three give-ups in a row, Discover closes for the session with one line in the log; `:discover again` tries anew.
order: 63
risk: A slow library makes Discover show records never played instead of its taste list for a while, or the list never comes
test: `tests/home_discover.rs` (a job that never answers is given up and the never-played list comes)
where: `cargo test --locked`
state: exists
