type: Fixed
Discover on the home page no longer stays at "Putting the list together" on a large library that is synced from a server for many minutes. A list that is there stays on the page while the library checks it or the program makes a new one, and only a page with no list at all shows the waiting place. Discover does one job at a time and rests a minute between two of them, however often the library changes or you play; a list made before your first plays is kept for the session and made anew once there are plays, at most every three minutes. The waiting sentence counts from the first request, also across restarts, and the place closes for good when the first run finds nothing. Up from the first shelf reaches the tiles as soon as there are some, and the list is made from the most used genres within a few seconds (#293).
order: 63
risk: Discover is slow to show or never shows on a large library, a list is stale for longer than a minute after a play, or the cursor jumps when the list is checked
test: `tests/home_discover_busy.rs` (a library that changes every 200 ms, with and without plays: tiles within seconds and they stay, one job at a time; Up reaches Discover), `tests/home_discover.rs`, `tests/home_discover_empty.rs`
where: `cargo test --locked`
state: exists
