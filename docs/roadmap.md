# Roadmap

What chiltuipa will be able to do, in the order it is planned. The order can
change with what people ask for. Bugs, wishes and ideas are welcome as
[issues](https://github.com/aclater/chiltuipa/issues).

A ticked line is in a build you can install. Nothing here has a date: a
feature comes out as soon as it is tested and reviewed.

The list is kept up with the code: every pull request that finishes a feature ticks
its line in the same change, and a new wish gets a line when it is accepted. A line
written as "in the next build" is on the main branch but not yet in a release. A ticked line says
since which version, as "(since 0.1.0-2)"; a script checks this (see [releasing](releasing.md)).
When a section grows long, finished lines move to the section "Done" at the end of this page,
by hand, with their "since" text.

## Now: easy to use

- [x] Arrow keys beside the vi keys, a line with the keys that matter, and every usual way to quit ([#2](https://github.com/aclater/chiltuipa/issues/2), [#3](https://github.com/aclater/chiltuipa/issues/3), [#4](https://github.com/aclater/chiltuipa/issues/4)) (since 0.1.0-demo.3)
- [x] Play from streaming plugins, such as Qobuz and Spotify ([#33](https://github.com/aclater/chiltuipa/issues/33)) (since 0.1.176)
- [x] Network access for the Flatpak, so that servers and streaming work there too ([#45](https://github.com/aclater/chiltuipa/issues/45)) (since 0.1.176)
- [ ] Run beside Chilpa, each with its own window: written, in review for the next build ([#56](https://github.com/aclater/chiltuipa/issues/56)); media keys that follow the program in use and control of one from the other ([#9](https://github.com/aclater/chiltuipa/issues/9))
- [ ] Say who paused or stopped the music (a headset, a key, another program) and start the track again by itself when the sound output breaks, for example when a Bluetooth headset connects ([#35](https://github.com/aclater/chiltuipa/issues/35)); the rules are written (`chilpa-resume`, in demo 4), the status line and the call are not
- [ ] One entry for an album you have several copies of, and a choice of the copy ([#5](https://github.com/aclater/chiltuipa/issues/5)); in demo 4 the copies are one entry and the album page shows each copy; choosing one is still to come
- [ ] A package repository for Fedora, so that updates come with the system's own

## Next: at home in the terminal

- [ ] A headless player: leave it playing in the background and come back to it, like tmux but simpler; also with no window at all, for a music computer without a screen ([#38](https://github.com/aclater/chiltuipa/issues/38))
- [ ] Control Chilpa from chiltuipa and the other way round ([#9](https://github.com/aclater/chiltuipa/issues/9)), with a setup of its own or in sync with Chilpa's ([#8](https://github.com/aclater/chiltuipa/issues/8))
- [ ] A home page: what you played last, what is new, with the view you choose, and a side bar ([#40](https://github.com/aclater/chiltuipa/issues/40))
- [x] Mouse support, a first part: rows, double click, wheel, tabs and the progress line (the rest stays on [#1](https://github.com/aclater/chiltuipa/issues/1))
- [ ] Colours, themes and a few icons ([#25](https://github.com/aclater/chiltuipa/issues/25))

## Then: a complete player

- [ ] Playlists, ratings and an editable queue ([#12](https://github.com/aclater/chiltuipa/issues/12), [#15](https://github.com/aclater/chiltuipa/issues/15), [#16](https://github.com/aclater/chiltuipa/issues/16))
- [ ] Folders, genres, years and composers ([#13](https://github.com/aclater/chiltuipa/issues/13), [#14](https://github.com/aclater/chiltuipa/issues/14))
- [ ] Settings, plugins and music servers from inside the program ([#11](https://github.com/aclater/chiltuipa/issues/11), [#19](https://github.com/aclater/chiltuipa/issues/19), [#20](https://github.com/aclater/chiltuipa/issues/20))
- [ ] Lyrics that follow the song, and everything about a track or album ([#21](https://github.com/aclater/chiltuipa/issues/21), [#22](https://github.com/aclater/chiltuipa/issues/22))
- [ ] Choose the output, with proof of what reaches it; external DACs and native DSD ([#17](https://github.com/aclater/chiltuipa/issues/17), [#18](https://github.com/aclater/chiltuipa/issues/18))
- [ ] Other languages ([#27](https://github.com/aclater/chiltuipa/issues/27))

## Around the house

- [ ] Control a player on another machine, with certificates on both sides and a yes for every new pairing ([#41](https://github.com/aclater/chiltuipa/issues/41))
- [ ] Sonos ([#47](https://github.com/aclater/chiltuipa/issues/47))
- [ ] Roon, in both directions ([#48](https://github.com/aclater/chiltuipa/issues/48))
- [ ] The same music in several rooms, in sync ([#43](https://github.com/aclater/chiltuipa/issues/43)). The hardest one: it starts with a trial, and there is no promise yet.

## All the time

- [ ] Every feature drops into Chilpa as it is, in crates of its own. If one does not, that is a [bug](https://github.com/aclater/chiltuipa/labels/drop-in).
- [ ] Accessible: WCAG 2.1 AA (which also covers Section 508) and screen readers, tested with a real one ([#26](https://github.com/aclater/chiltuipa/issues/26))
- [ ] New Chilpa versions supported within a day ([#31](https://github.com/aclater/chiltuipa/issues/31))
- [ ] More tests with every feature: sound bit for bit, the library never damaged, libraries of 100,000 tracks ([#28](https://github.com/aclater/chiltuipa/issues/28), [#30](https://github.com/aclater/chiltuipa/issues/30))
- [ ] The sound that is calculated is measured with audioproof in CI, against stored limits: DSD to PCM and the volume first, then sample-rate changes, equaliser, ReplayGain, surround ([#113](https://github.com/aclater/chiltuipa/issues/113))

Chilpa has [its own roadmap](https://github.com/vicrodh/chilpa/blob/main/docs/roadmap.md).
Where both plan the same thing, such as a daemon, a control API or controlling
one machine from another, chiltuipa follows Chilpa's way as soon as there is one.

## Done

Finished lines that were moved here from the sections above, each with the version it came in.
