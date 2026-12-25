# chilpa-mix

A list of songs from one song. Plain data in, plain data out: no terminal code, no I/O, no clock, no network, no Chilpa crate. Named like Chilpa's core crates so that Chilpa could take it as it is; it is not Chilpa's and is not published (`publish = false`).

- `Library::new`: reads the songs once (tags, favorites, ratings, plays); keep it, a list from it takes milliseconds.
- `Library::mix`: the songs that fit one song best, each with its reasons as data (`Why`) and in plain English; limits for each artist and album, no song twice, the same answer for the same question. `Options::variation` gives another list.
- `Library::mix_allowed`: the same, and asks an `Allow` for every song whether it may be chosen, for whoever keeps a list of artists that must never come.
- `Endless`: a list that goes on, some songs at a time, from the first song and from what was heard and skipped since; no song twice within 500, no artist twice within ten, bounded whatever the number of steps.

`cargo run -p chilpa-mix --example list` makes a list with nothing else around it. The rules and what was measured: [more-like-this.md](../docs/more-like-this.md). Chiltuipa shows it as the page Song Swarm (`chiltuipa/src/app/mix.rs`).
