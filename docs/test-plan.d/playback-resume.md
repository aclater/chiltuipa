order: 100
risk: A pause from a headset or a broken output ends playback and nobody sees why, or the program restarts in a loop
test: `chilpa-resume` unit tests and the generated-sequence test `tests/sequences.rs` (no two automatic starts under 10 s apart, none after a pause or stop); the real-session harness (MPRIS pause on a private bus, a sink removed during play) comes with the terminal change
where: `cargo test --locked`
state: exists (rules); harness planned
