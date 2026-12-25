type: Added
The home page shows shelves of covers (recently played, recently added, most played, Chilpa's lists of the week, and Discover: records of your own library like what you played lately, with the reason, no network), as many whole shelves as the window holds and the top of the next one, in the order Chilpa's own setting gives. The tile under the cursor is told whole in one line at the bottom, which the terminal cursor sits on. Keys: h j k l and the arrows, Tab, Home, End, PageUp, PageDown, g g, G; `v` switches to the plain list, which a screen reader always gets; `:discover on|off|again`. What Chilpa's blacklist hides, by artist, album or genre, is in no shelf. A new profile sees five sections of Chilpa's where there were three: Playlists of the week and Recently played playlists came to them; a choice made in Chilpa is kept (#40).
order: 62
risk: A shelf shows what the blacklist hides, the cursor is lost or a key is slow on a large library, or a screen reader hears less than the list says
test: `tests/home_shelves.rs` (layout, keys, week shelf opens, cursor line, lines view), `tests/home_discover.rs` and `tests/home_discover_empty.rs` (reasons, cache, blacklist, off), `tests/home.rs`, unit tests of `shelf_layout.rs`, `chilpa-home` and `chilpa-mix`
where: `cargo test --locked`
state: exists
