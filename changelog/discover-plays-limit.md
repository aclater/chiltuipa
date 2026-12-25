type: Fixed
Discover no longer waits for ever: a job that makes or checks the list and takes longer than 20 seconds is given up, the query thread is started anew, the shelf shows records never played, and one line in the log says why. `:discover again` is no longer a silent no-op behind a job that never ends.
order: 63
risk: A slow library makes Discover show records never played instead of its taste list for a while, or the list never comes
test: `tests/home_discover.rs` (a job that never answers is given up and the never-played list comes)
where: `cargo test --locked`
state: exists
