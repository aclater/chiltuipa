type: Fixed
A search you are browsing keeps its place when the library changes in the background: the cursor, the opened groups and the results of the streaming services stay, and the streaming services are not asked again (#281).
order: 64
risk: An open search jumps to the top, closes its groups or asks the streaming services again at each change of the library
test: `tests/search_keeps_place.rs` (library changes under a search with an opened group and the cursor on row 12; the source is asked once)
where: `cargo test --locked`
state: exists
