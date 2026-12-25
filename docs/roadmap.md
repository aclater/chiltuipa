# Roadmap

What chiltuipa will be able to do, in the order it is planned. The order can
change with what people ask for. Bugs, wishes and ideas are welcome as
[issues](https://github.com/chiltuipa/chiltuipa/issues).

A ticked line is in a build you can install. Nothing here has a date: a
feature comes out as soon as it is tested and reviewed.

The list is kept up with the code: every pull request that finishes a feature ticks
its line in the same change, and a new wish gets a line when it is accepted. A ticked line says
since which version, as "(since 0.1.0-2)"; a script checks this (see [releasing](releasing.md)).
When a section grows long, finished lines move to the section "Done" at the end of this page,
by hand, with their "since" text.

## Now: easy to use

- [x] Arrow keys beside the vi keys, a line with the keys that matter, and every usual way to quit (part of [#2](https://github.com/chiltuipa/chiltuipa/issues/2), [#3](https://github.com/chiltuipa/chiltuipa/issues/3), [#4](https://github.com/chiltuipa/chiltuipa/issues/4)) (since 0.1.0-demo.3)
- [ ] Arrow keys and quit commands, what is left: tests for Backspace, Ctrl+H and the Esc delay; what `:q` does once the remote window exists; the key line and the help from one key table ([#2](https://github.com/chiltuipa/chiltuipa/issues/2), [#3](https://github.com/chiltuipa/chiltuipa/issues/3), [#4](https://github.com/chiltuipa/chiltuipa/issues/4))
- [x] Play from streaming plugins, such as Qobuz and Spotify ([#33](https://github.com/chiltuipa/chiltuipa/issues/33)) (since 0.1.176)
- [x] Network access for the Flatpak, so that servers and streaming work there too ([#45](https://github.com/chiltuipa/chiltuipa/issues/45)) (since 0.1.176)
- [x] Run beside Chilpa on one library, each with its own window, a second chiltuipa told plainly ([#56](https://github.com/chiltuipa/chiltuipa/issues/56)) (since 0.1.217)
- [x] The lock screen, the media keys and the application menu show Chiltuipa with its own icon, from the rpm, deb and Flatpak ([#109](https://github.com/chiltuipa/chiltuipa/issues/109), [#125](https://github.com/chiltuipa/chiltuipa/issues/125)) (since 0.1.217)
- [x] The arrow keys speak the row in a screen reader; `j`, `k` and Down at the end of a list not yet (part of [#26](https://github.com/chiltuipa/chiltuipa/issues/26)) (since 0.1.217)
- [x] A music server that does not answer is named when you play or queue from it (part of [#10](https://github.com/chiltuipa/chiltuipa/issues/10), which stays open) (since 0.1.217)
- [x] The sound that is calculated is measured in CI with audioproof: DSD to PCM and the volume (part of [#113](https://github.com/chiltuipa/chiltuipa/issues/113)) (since 0.1.217)
- [ ] Media keys that follow the program in use, and control of one from the other ([#9](https://github.com/chiltuipa/chiltuipa/issues/9))
- [ ] Say who paused or stopped the music (a headset, a key, another program) and start the track again by itself when the sound output breaks, for example when a Bluetooth headset connects ([#35](https://github.com/chiltuipa/chiltuipa/issues/35)); the rules written for it (`chilpa-resume`, in 0.1.176) are taken out again, as nothing used them and Chilpa 0.1.6 names an output that takes no audio
- [x] The copies of an album are one entry and the album page shows each copy (part of [#5](https://github.com/chiltuipa/chiltuipa/issues/5)) (since 0.1.176)
- [ ] Choose the copy of an album ([#5](https://github.com/chiltuipa/chiltuipa/issues/5))
- [ ] A compilation from a music server as one album, not one per artist ([#117](https://github.com/chiltuipa/chiltuipa/issues/117))
- [ ] A package repository for Fedora, so that updates come with the system's own

## Next: at home in the terminal

- [ ] A headless player: leave it playing in the background and come back to it, like tmux but simpler; also with no window at all, for a music computer without a screen ([#38](https://github.com/chiltuipa/chiltuipa/issues/38))
- [ ] Control Chilpa from chiltuipa and the other way round ([#9](https://github.com/chiltuipa/chiltuipa/issues/9)), with a setup of its own or in sync with Chilpa's ([#8](https://github.com/chiltuipa/chiltuipa/issues/8))
- [ ] A home page: what you played last, what is new, with the view you choose, and a side bar ([#40](https://github.com/chiltuipa/chiltuipa/issues/40))
- [ ] Mouse support, a first part: rows, double click, wheel, tabs and the progress line (the rest stays on [#1](https://github.com/chiltuipa/chiltuipa/issues/1))
- [ ] Colours, themes and a few icons ([#25](https://github.com/chiltuipa/chiltuipa/issues/25))

## Then: a complete player

- [ ] Playlists, ratings and an editable queue ([#12](https://github.com/chiltuipa/chiltuipa/issues/12), [#15](https://github.com/chiltuipa/chiltuipa/issues/15), [#16](https://github.com/chiltuipa/chiltuipa/issues/16))
- [ ] Song Swarm, a playlist from one song with the reason for every song: the page is there, without end if wanted; streaming services and the sound part are not (part of [#143](https://github.com/chiltuipa/chiltuipa/issues/143))
- [ ] The folders of the library: look through them, add, read again and take out ([#13](https://github.com/chiltuipa/chiltuipa/issues/13))
- [ ] Genres, years and composers ([#14](https://github.com/chiltuipa/chiltuipa/issues/14))
- [ ] Settings, plugins and music servers from inside the program ([#11](https://github.com/chiltuipa/chiltuipa/issues/11), [#19](https://github.com/chiltuipa/chiltuipa/issues/19), [#20](https://github.com/chiltuipa/chiltuipa/issues/20))
- [ ] Lyrics that follow the song, and everything about a track or album ([#21](https://github.com/chiltuipa/chiltuipa/issues/21), [#22](https://github.com/chiltuipa/chiltuipa/issues/22))
- [ ] Choose the output, with proof of what reaches it; external DACs and native DSD ([#17](https://github.com/chiltuipa/chiltuipa/issues/17), [#18](https://github.com/chiltuipa/chiltuipa/issues/18))
- [ ] Other languages ([#27](https://github.com/chiltuipa/chiltuipa/issues/27))

## Around the house

- [ ] Control a player on another machine, with certificates on both sides and a yes for every new pairing ([#41](https://github.com/chiltuipa/chiltuipa/issues/41))
- [ ] Sonos ([#47](https://github.com/chiltuipa/chiltuipa/issues/47))
- [ ] Roon, in both directions ([#48](https://github.com/chiltuipa/chiltuipa/issues/48))
- [ ] The same music in several rooms, in sync ([#43](https://github.com/chiltuipa/chiltuipa/issues/43)). The hardest one: it starts with a trial, and there is no promise yet.

## All the time

- [ ] Every feature drops into Chilpa as it is, in crates of its own. If one does not, that is a [bug](https://github.com/chiltuipa/chiltuipa/labels/drop-in).
- [ ] Accessible: WCAG 2.1 AA (which also covers Section 508) and screen readers, tested with a real one ([#26](https://github.com/chiltuipa/chiltuipa/issues/26))
- [ ] New Chilpa versions supported within a day ([#31](https://github.com/chiltuipa/chiltuipa/issues/31))
- [ ] More tests with every feature: sound bit for bit, the library never damaged, libraries of 100,000 tracks ([#28](https://github.com/chiltuipa/chiltuipa/issues/28), [#30](https://github.com/chiltuipa/chiltuipa/issues/30))
- [ ] More of the sound that is calculated measured with audioproof in CI, against stored limits: sample-rate changes, equaliser, ReplayGain, surround ([#113](https://github.com/chiltuipa/chiltuipa/issues/113))

Chilpa has [its own roadmap](https://github.com/vicrodh/chilpa/blob/main/docs/roadmap.md).
Where both plan the same thing, such as a daemon, a control API or controlling
one machine from another, chiltuipa follows Chilpa's way as soon as there is one.

## Done

Finished lines that were moved here from the sections above, each with the version it came in.
