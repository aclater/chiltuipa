type: Fixed
When the sound output you chose goes away while music plays (a USB DAC pulled out) and Chilpa pauses and falls back to System, the program says once "The output X is gone. Paused at M:SS." It now remembers the output from before the pause, so Chilpa putting System in its place no longer hides the sentence; it shows in a window of its own player too and goes to the log. A pause you asked for, a change of output by you and "System" itself say nothing (#38).
order: 63
risk: The sentence is missing after an unplugged output, or it is said after a pause or a change of output the listener made
test: unit tests of `player/output_watch.rs`; scenario B4a of `tests/screen_reader/scenarios_background.sh` (PipeWire with a null sink that is removed)
where: `cargo test --locked -p chiltuipa --lib output_watch`
state: exists
