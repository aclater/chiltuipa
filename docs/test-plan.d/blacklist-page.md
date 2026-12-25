order: 52
risk: The blacklist page lists something other than Chilpa's list, takes off or clears more than was asked, clears a list without the question, loses the list when it is switched off, or a key blocks without saying how to undo it
test: `tests/blacklist_page.rs`: the page and Chilpa's list agree after every change; `n` keeps, `y` clears only the open list; the switch keeps every entry; B and b are free in all three keymaps of Chilpa; Manage in the settings opens it; a row that is listed and still shown says so
where: `cargo test --locked`
state: exists
