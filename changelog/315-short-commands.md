type: Added
A shortened command runs when only one fits: `:det` is `:detach`. The notice says which one ran (`:detach`). When several begin so (`:pl`), nothing runs, no error is shown, and they are named behind the line (and said by a screen reader as the notice); Tab and Shift+Tab go through them and the typed text stays. A whole word always wins (`:q`, `:set`). A command that closes or blocks (`:tabclose`, `:quit`, `:block`, `:restart`) is completed in the line from a short form and runs with the second Enter. Not yet: the dim rest of the word behind the cursor, and the completion of words that follow a command (#315).
order: 66
risk: A short word runs a command the listener did not mean, or an exact command stops working because a longer one begins with it
test: `chiltuipa/tests/short_commands.rs` (four tests, seen red without the change), unit tests of `short_command.rs`
where: `cargo test --locked`
state: exists
