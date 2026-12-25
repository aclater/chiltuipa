order: 72
risk: A list from one song has a song twice, ignores a cap, leaves a song without a reason, changes between runs, panics on an empty library, mixes up groups that overlap, is shorter than asked for in a large library, or carries a control character in a reason
test: `chilpa-mix`: unit tests of each rule, property tests on generated libraries (any library, seed and options), a synthetic library of five overlapping groups that the list must keep together, a larger one with coarse and missing tags where the list must find more than twice the songs of "same genre, shuffled" and not fall below what was measured; 100,000 songs, hostile tags and 320,000 different genres with a time bound (`tests/scale.rs`)
where: `cargo test -p chilpa-mix --locked`
state: exists (tags, favorites and ratings; sound planned)
