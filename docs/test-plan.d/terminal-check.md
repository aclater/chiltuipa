order: 211
risk: A terminal shows the covers wrongly (missing, left behind, sent again and again), or the program leaves it in a bad state
test: chiltuipa runs in real terminals (kitty, foot, xterm with sixel, a VTE terminal, each also in tmux) with a generated library of covers of plain colours; a picture of the window and the bytes the program sent are checked
where: workflow terminals (nightly, by hand, and for pull requests that touch drawing code); tests/terminals, tools/terminals
state: partial: kitty, foot, xterm, Xfce Terminal (VTE) and tmux seen by the check (nightly); the rest not tried
What is checked, per terminal, in a Fedora 45 container, with eight generated albums (eight plain colours, one without a cover) and no real music:

1. The program starts and the first page with albums is on the screen within seconds; the answer of `chiltuipa --probe` is kept as text.
2. The picture protocol that `--probe` names is the best this terminal has (the table in `tests/terminals/terminals.sh`).
3. The covers are on the screen: a picture of the window is taken, and at each place where the program says it drew a picture the known colour must be there; pixels of a cover colour where no picture belongs are counted and must be nearly none.
4. A walk: the home page, down the shelves, a search, an album page, back, the `o` menu over a cover, a resize. After each step the same colour check runs again: no remains, no holes.
5. From the bytes between the terminal and the program (`script` is the proxy): the number of pictures sent for each step against the number of new places, and the number of screen clears. A step that changes nothing sends nothing and clears nothing.
6. Keys: the arrows, Enter, Esc, Ctrl+C (the question), F4 to F6 (no key code written on the screen as text), `:q`; the mouse click and the wheel.
7. The end: every mode the program switched on is off again, the terminal's settings are as before, and nothing was typed into the shell afterwards.

What it does not prove: macOS and Windows terminals (iTerm2, Terminal.app, Windows Terminal: not run, see the notes in the workflow's pull request); real graphics hardware (software drawing only); a person's eyes (the pictures of each step are kept for 7 days as the artifacts of the run).

How a step is known to go red: run the workflow by hand with `old_ref` set to a commit without a fix (for the calm sixel drawing: `9a7615b`): foot and xterm must be red on the count of pictures or screen clears.
