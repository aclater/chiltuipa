# Known limits

What chiltuipa 0.3.0 cannot do or has not been tried on. Each line links the open issue where there is one, so you can see where it stands or add what you saw.

## Not there yet

- Renaming and reordering playlists, taking a track out of one, their import and export; deleting a playlist of a music server or changing one of a plugin; sorting and filtering by ratings; and installing or updating plugins: what is in the program today is in the [guide](guide.md); the rest is in the [roadmap](roadmap.md) with its issues ([#12](https://github.com/chiltuipa/chiltuipa/issues/12), [#15](https://github.com/chiltuipa/chiltuipa/issues/15), [#20](https://github.com/chiltuipa/chiltuipa/issues/20)).
- Setting up DLNA servers and offline copies of albums ([#19](https://github.com/chiltuipa/chiltuipa/issues/19)); Jellyfin and Plex can be added but were not tried. Giving a file to a chiltuipa that is already running ([#23](https://github.com/chiltuipa/chiltuipa/issues/23)): `chiltuipa FILE` starts another window.
- Runs of silent tracks are folded on a record's page, not on the joined page of a compilation, and `:skipsilent on` works only for a track started on a record's page.
- A password typed on the servers page is overwritten in memory by chiltuipa after use; the copy the sign-in makes is freed without that ([#218](https://github.com/chiltuipa/chiltuipa/issues/218)).
- Folders of the library whose names are not valid UTF-8 can be taken out only in Chilpa, and the Flatpak and the plain archive have no manual page (`chiltuipa --man` prints it) ([#222](https://github.com/chiltuipa/chiltuipa/issues/222)).
- With the mouse: right click, the cover grid, clicks on the lyrics and the buttons of the player ([#1](https://github.com/chiltuipa/chiltuipa/issues/1)).
- Running in the background and coming back to it ([#38](https://github.com/chiltuipa/chiltuipa/issues/38)).
- Genres, years and saved filters, other languages ([#14](https://github.com/chiltuipa/chiltuipa/issues/14), [#27](https://github.com/chiltuipa/chiltuipa/issues/27)); the new pages show English in every language until their texts are translated.
- Playing on Sonos or Roon, in sync on several machines, or as a speaker in the Spotify app ([#47](https://github.com/chiltuipa/chiltuipa/issues/47), [#48](https://github.com/chiltuipa/chiltuipa/issues/48), [#43](https://github.com/chiltuipa/chiltuipa/issues/43), [#122](https://github.com/chiltuipa/chiltuipa/issues/122)).
- A panic, SIGKILL and a power cut still lose the last change of a setting (volume, infinite play). Every other way out (`:q`, Ctrl+Q, a closed terminal, a stop from outside) waits up to 2 seconds for Chilpa's writer first.

## Sound

- It has been played on one laptop through PipeWire shared with other programs. Exclusive output, external converters (DACs) and native DSD are untested ([#18](https://github.com/chiltuipa/chiltuipa/issues/18)).
- Where the sound is calculated (DSD to PCM, volume below 100 %) it is measured against stored limits; where nothing may change it is compared bit for bit. This measures the calculation, not a DAC or loudspeakers.
- Playback may stop when the sound moves to a Bluetooth headset ([#35](https://github.com/chiltuipa/chiltuipa/issues/35)).

## Screen readers

- Only Orca 51 in a VTE terminal (GNOME Terminal and Xfce's terminal are of this kind) has been tried, in a machine test; no blind user has tried it yet. Braille displays, other screen readers and other terminals were not tried.
- Orca older than 49 may not be reported by the desktop: use `--screen-reader on`. The Flatpak was not tried with a screen reader, and its sandbox may hide the reader from chiltuipa: use the option there too.
- "End of list" can be spoken twice after the arrow keys ([#210](https://github.com/chiltuipa/chiltuipa/issues/210)). A page opened with a command and Enter is read in full, and sometimes its last lines twice, when the terminal hands it over in two pieces.
- Pages that show only a message (Loading, Failed, Nothing here, No playlists yet) leave the cursor on the tab row ([#211](https://github.com/chiltuipa/chiltuipa/issues/211)).
- Not tested: the playlist notices "{} was not deleted; it is still there", "Sent ... to ...", "{} cannot take these tracks" and the reasons a playlist takes none (they need a server that refuses or answers later), and "Nothing was added to {}: it has tracks like these" ([#213](https://github.com/chiltuipa/chiltuipa/issues/213)).
- While you type a command, the suggestions of the command line are not shown; Tab still completes.
- When you move into another section of a list, the name of the section is not said; it is read when the page opens.

## Terminal

- After Ctrl+Z and `fg` the terminal may need a redraw ([#106](https://github.com/chiltuipa/chiltuipa/issues/106)); `TERM=xterm-mono` is drawn in 256 colours ([#107](https://github.com/chiltuipa/chiltuipa/issues/107)).
- Covers: only kitty, xterm (sixel) and VTE (blocks) were seen working; other terminals are not tried (see the table in the README).

## Libraries and servers

- Chilpa 0.1.6 changed the library format (version 72), and chiltuipa 0.3.0 needs exactly that. A library of an older Chilpa is raised once, after a question, with a copy kept beside it (`chiltuipa --upgrade-library`, see "Update" in the [guide](guide.md#update)); afterwards Chilpa 0.1.5 and chiltuipa 0.2.0 no longer open it. The step back is the copy ([#228](https://github.com/chiltuipa/chiltuipa/issues/228)).
- Large libraries are tested with 100,000 synthetic files. On the 0.3.0 program with Chilpa 0.1.6, measured once: first screen 0.94 s, the longest key or tick while scrolling 55 ms, a search 19 ms, peak memory 165 MiB, the first rows of the home page 0.45 s. The first scan is not slower than before: 60,000 songs took 56 s on 0.3.0 and 51 s and 49 s on 0.2.0, on one machine (the scan of 100,000 songs in the same test took longer on a busy machine and is not a comparison). Real libraries of that size were not tried, and the queue was not measured ([#28](https://github.com/chiltuipa/chiltuipa/issues/28)).
- Compilations that a music server tore into one album for each artist are joined without a limit on the size of the library, when they share title, year and folder (see the guide). Tried with a Navidrome; other servers were not ([#117](https://github.com/chiltuipa/chiltuipa/issues/117)).
- Beside desktop Chilpa on one library: the media keys go to the program that started last, and if both save the queue the one that saves last wins.
- When a music server goes away, chiltuipa says so and comes back when it does; what is still known to be wrong with an existing Chilpa setup is in [#10](https://github.com/chiltuipa/chiltuipa/issues/10).
- There is no ban of our own: what Chilpa's blacklist hides is left out everywhere chiltuipa starts or queues music, but the list is changed only in the desktop Chilpa for now ([#215](https://github.com/chiltuipa/chiltuipa/issues/215)). Songs already in the queue stay in it.
- Song Swarm does not leave out songs you heard a short while ago: Chilpa's interface does not pass on when a song was played. It knows what the tags, your plays, favorites, ratings and playlists say, and who sounds alike when Chilpa has that answer or `:swarm similar on` lets it ask. A list follows the genres the tags name. Songs tagged only "Rock" or "Alternative" get other songs of these broad genres, or a short list: a blues song by a garage rock band does not lead to blues without similar artists, and with them only as far as the answer goes (no real answer was tried in the tests). The first year of a song and what sounds alike by Chilpa's analysis are not in Chilpa's interface. Only songs of your library come in. ([#143](https://github.com/chiltuipa/chiltuipa/issues/143)).

## Systems

- Linux on x86_64 only: Fedora 44 and 45, Debian 13, Ubuntu 24.04, Flatpak and the plain archive. Other distributions, ARM and macOS are not supported yet ([#29](https://github.com/chiltuipa/chiltuipa/issues/29)).
- The zip library (version 8.6.0, also in Chilpa 0.1.6) that Chilpa unpacks plugin packages, program updates and the package of the beets runtime with has published security advisories; it waits for a newer Chilpa, and chiltuipa itself does not call it. If automatic plugin updates are on in Chilpa's settings, they also run in chiltuipa once the plugins page has been opened.
- Packages are not signed yet; check them against `SHA256SUMS`.
- Since Chilpa 0.1.6 a setting is in force at once and written to its file a moment later by a thread of Chilpa's own. A program killed within that moment (`kill -9`, power cut) can lose the last change; the test waits for the file.
- The library of Chilpa 0.1.6 and newer is version 72. This chiltuipa needs exactly that: an older library is not opened (start the desktop Chilpa once, or `chiltuipa --upgrade-library`), a newer one is never written (update chiltuipa). After an upgrade an older desktop Chilpa refuses the library and says to update it; it does not write into it (read in the code of Chilpa 0.1.5, not tried with the real window).
- Forward in the history: `Alt + Right` and `Ctrl + I`. A terminal without a keyboard protocol sends the same byte for `Ctrl + I` as for Tab, so there the key moves between the groups of a page; `Alt + Right` works everywhere ([#243](https://github.com/chiltuipa/chiltuipa/issues/243)).

- The sign of a source (#244): the service's own icon is drawn in kitty only (also through tmux); iTerm2, sixel and every other terminal show the emoji or the letter. xterm and the Linux console get plain letters, because an emoji cannot be expected there. The badges of neighbouring rows touch. A single letter is written in its wide form (U+FF21 to U+FF3A), which a system with few fonts may not have. Where the terminal does not say its text colour, a picture on the chosen row stands on the page's background. Only the search page, a record's page and the line of what plays have the sign; the queue, playlists, artists and the home page do not yet.
