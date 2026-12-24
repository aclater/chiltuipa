order: 330
risk: Tag text carries terminal escape sequences
test: A test that feeds tags with escape sequences and checks the bytes written to the terminal
where: CI
state: partial: a unit test of `ui::fit` (`ui.rs`) shows the escape byte is dropped; no test of the bytes written to the terminal, none for the paste filter (`app/input.rs`), none for bidirectional overrides, which are not removed
