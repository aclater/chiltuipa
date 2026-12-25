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

- [ ] Move to Chilpa 0.1.6 (library version 72) as a small release of its own: `--upgrade-library` from 60 to 72 on copies, and the blacklist of Chilpa 0.1.6 respected wherever music starts ([#228](https://github.com/chiltuipa/chiltuipa/issues/228))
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
- [ ] Say who paused or stopped the music (a headset, a key, another program) and start the track again by itself when the sound output breaks, for example when a Bluetooth headset connects ([#35](https://github.com/chiltuipa/chiltuipa/issues/35)); the rules are written (`chilpa-resume`, in 0.1.176), the status line and the call are not
- [x] The copies of an album are one entry and the album page shows each copy (part of [#5](https://github.com/chiltuipa/chiltuipa/issues/5)) (since 0.1.176)
- [ ] Choose the copy of an album ([#5](https://github.com/chiltuipa/chiltuipa/issues/5))
- [ ] A compilation from a music server as one album, not one per artist ([#117](https://github.com/chiltuipa/chiltuipa/issues/117)); Joined into one album for servers that tear it, the artist of each song shown (0.2.0); the other servers are open.
- [ ] A package repository for Fedora, so that updates come with the system's own

## Next: at home in the terminal

- [ ] A headless player: leave it playing in the background and come back to it, like tmux but simpler; also with no window at all, for a music computer without a screen ([#38](https://github.com/chiltuipa/chiltuipa/issues/38))
- [ ] Control Chilpa from chiltuipa and the other way round ([#9](https://github.com/chiltuipa/chiltuipa/issues/9)), with a setup of its own or in sync with Chilpa's ([#8](https://github.com/chiltuipa/chiltuipa/issues/8))
- [ ] A home page: what you played last, what is new, with the view you choose, and a side bar ([#40](https://github.com/chiltuipa/chiltuipa/issues/40)); First version in 0.2.0 (recently played and added albums, most played tracks); the covers, the side bar and a discover section are open.
- [x] Mouse support, a first part: rows, double click, wheel, tabs and the progress line (the rest stays on [#1](https://github.com/chiltuipa/chiltuipa/issues/1)) (since 0.2.0)
- [ ] Colours, themes and a few icons ([#25](https://github.com/chiltuipa/chiltuipa/issues/25)); Themes (`:theme`) are in 0.2.0; icons are open.

## Then: a complete player

- [ ] Playlists, ratings and an editable queue ([#12](https://github.com/chiltuipa/chiltuipa/issues/12), [#15](https://github.com/chiltuipa/chiltuipa/issues/15), [#16](https://github.com/chiltuipa/chiltuipa/issues/16)); In 0.2.0: playlists (make, fill, play, delete), ratings and hearts, queue editing. Open: renaming, reordering and import of playlists, and the playlists of servers.
- [ ] Folders, genres, years and composers ([#13](https://github.com/chiltuipa/chiltuipa/issues/13), [#14](https://github.com/chiltuipa/chiltuipa/issues/14))
- [ ] Settings, plugins and music servers from inside the program ([#11](https://github.com/chiltuipa/chiltuipa/issues/11), [#19](https://github.com/chiltuipa/chiltuipa/issues/19), [#20](https://github.com/chiltuipa/chiltuipa/issues/20)); In 0.2.0: a settings page and a plugins page. Open: servers from inside the program, installing plugins.
- [ ] Lyrics that follow the song, and everything about a track or album ([#21](https://github.com/chiltuipa/chiltuipa/issues/21), [#22](https://github.com/chiltuipa/chiltuipa/issues/22)); In 0.2.0: the lyrics page. Open: the page about a track and an album.
- [ ] Choose the output, with proof of what reaches it; external DACs and native DSD ([#17](https://github.com/chiltuipa/chiltuipa/issues/17), [#18](https://github.com/chiltuipa/chiltuipa/issues/18)); In 0.2.0: an outputs page and `--output`. Open: proof of what reaches an output beyond the file output, external DACs and native DSD.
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
