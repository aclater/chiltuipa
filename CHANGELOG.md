# Changelog

All notable changes are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); the project uses
[semantic versioning](https://semver.org/). Versions before 1.0 may change anything.

## [Unreleased]

## [0.3.0] - 2026-12-25

The packages are on its [release page](https://github.com/chiltuipa/chiltuipa/releases/tag/v0.3.0); built on Chilpa 0.1.6 (library version 72); read "Update" in the [guide](docs/guide.md#update) before you update.

### Added

- Playlists of music servers and plugins are listed next to the library's own, marked with the server's name as you gave it. A server's playlist opens and plays from the list; a server that does not answer is named and the queue stays. Playlists you may not change are marked read only, with the reason in the picker.
  Adding to a playlist that already holds the track says it is already in, and deleting a playlist says "Deleted" only when it is gone; if it is still there the notice says so.
- The folders page (`T` or `:folders`) lists the folders your library is made of and says when one is not found on disk. Enter opens a folder, and plays a song with the rest of its folder; Left goes up. `a` adds a folder, `r` reads them all again, and `d` takes one out of the library after a question. Your files are never changed, moved or deleted.
- A music servers page (`:servers`): the servers Chilpa knows with their state in words (does not answer, off, syncing, plain http). `a` adds a Navidrome or other OpenSubsonic server, a Jellyfin server or a Plex server step by step (address, user and password typed as dots, which libraries); `s` syncs the server under the cursor, `d` turns it off or on, `x` removes it after saying how many tracks, albums and playlists go with it. The password goes only into Chilpa's own sign-in call, which keeps it in Chilpa's own store; this program never shows, logs or keeps it. Not in this first step: DLNA servers, editing a server, signing in again to a changed address, renaming it, and offline copies of albums. Part of #19. Characters typed with AltGr (`@`, `{`, `€`) are text in every field, also on terminals that report AltGr as Ctrl+Alt.
- `:info` (or "Information" in a track's menu) opens a page with everything known about the track and its album: tags, credits, quality, the signal path of the track that plays, and the text Chilpa fetches about them. The fetching runs in the background; the page fills in while it is open.
- Open files, folders and links (#23): `chiltuipa album/ song.flac` and the command `:open PATH` play files and folders as temporary media that is not added to the library and is never written to; they show on a page of their own (records and discs under headings, Enter plays from the row). A music link works the same way: `chiltuipa https://...` or `:open https://...` opens it in the library or where a plugin knows it (when several places have it, the first opens and the notice says how many there were). Only `https` links are taken, with no name or password in them, and a path with a control character or a line break is refused, with a sentence, before anything is read. New core crate `chilpa-open` (the checks, with tests and a fuzz target `open_text`). A second `chiltuipa` started with files while one runs is still refused by the profile lock; handing the files to the running one is the next step of #23. New texts, not yet in the nine catalogs of Chilpa (they fall back to English): "Reading what was opened", "Looking for that link", "Chilpa found nothing at that link", and the sentences of `chilpa-open`.
- Sleep timer and A-B loop (#24): `:sleep 30` stops playback after 30 minutes, also when another record was started in the meantime, and `:sleep off` takes it back (before, `:sleep off` did nothing). The time left shows beside the volume in whole minutes ("sleep 12 min left"), so the line changes once a minute, and the end is said. `:loop a` marks the start and `:loop b` the end of a part to repeat, `:loop off` lets it go; the marks show as "loop 1:05 to 2:10".
- `man chiltuipa` shows a manual page, and bash, zsh and fish complete the options and their values. Both are made from the same table as `--help`, so they cannot name an option the program lacks; `chiltuipa --man` and `chiltuipa --completion bash|zsh|fish` print them, and the rpm and deb packages install them.
- Some discs hide a last song behind dozens of silent tracks of a few seconds. On a record's page, three or more tracks in a row titled `[silence]` and shorter than ten seconds are one line, "84 silent tracks", that Enter opens in place; the hidden song stays a line of its own and plays. Playing is unchanged (the disc is meant that way, gapless stays exact) unless `:skipsilent on` is set, which leaves those tracks out of the queue when a track is started on a record's page; playing a whole record from a list does not honour it. Recognised by title and length only, never by loudness; nothing is written to the library or the files (#116).
- Song Swarm (part of #143): `R` on a song, a record, an artist or a playlist, or `:swarm`, lists 25 songs of the library that fit it (`:swarm 50` for more), each with the reason in words. `X` gives another list from the same song, `W` saves it as a playlist, Enter plays from the row. `E` switches Chilpa's infinite play on or off. What Chilpa's blacklist hides is in no list. The list is worked out on your computer from tags, favorites and ratings; `E` switches on Chilpa's infinite play, which may ask Last.fm with the artist and title of the song (also without a Last.fm sign-in); the first list reads the library, and the keys work meanwhile. Not yet: songs heard a short while ago are not left out, because Chilpa's interface does not pass on when a song was played.
- `chilpa-mix`, a playlist from one song (part of #143): scores the library against a seed from tags (genre, year, artist, shared albums, composer, label) and play history (played together, likes, ratings, recent plays), gives every song a short true reason, keeps to limits for each artist and album, leaves out other editions of a song, spoken and silent tracks, Christmas music out of season, and songs played a short while ago. The same input gives the same list, another number another list. Measured once on one real library, its lists held more fitting artists than "same genre, shuffled" (0.14 against 0.08, few artists tried). The rules and the measurement are in docs/more-like-this.md. Music servers are not asked. The Song Swarm page uses it; what the page cannot give it yet is in that document.

### Changed

- The rule for silent filler tracks is a crate of its own, `chilpa-silent`, so that Chilpa could take it as it is. The guide says what is true of `:set keymap`: it is chiltuipa's own setting.
- Pull requests that touch only documentation or crates nothing else depends on skip the unaffected test and drop-in jobs (they still report success), so checks come back sooner; main, releases and any change to workflows, scripts, lock file or patches run everything.
- Notices such as "Added 1 track to ..." and the progress of reading a folder are no longer drawn in the colour of an error; only an error of the player or of an output is. Notices about something that did not work say so in words.
- Built on Chilpa 0.1.6 (#228): its library version 72 is the one chiltuipa opens, so a library that the desktop Chilpa 0.1.6 has opened no longer stops chiltuipa. An older library is not opened and nothing is changed; the message says to start the desktop Chilpa once or run `chiltuipa --upgrade-library`, which now also names where the copy of the library lies and warns that a desktop Chilpa older than 0.1.6 refuses the upgraded library. Chilpa's blacklist is respected by everything chiltuipa starts or queues. `:infinite on` or `off` switches Chilpa's Infinite play (25 more songs like the last one when the queue is about to end; the same switch as the desktop, shown as "infinite" in the line under the player). `:lyrics source` asks every source once and then shows the next one each time (Chilpa 0.1.6 keeps what each gave). The line under the player names each change Chilpa makes to the samples. The switch for infinite play is taken over from the desktop Chilpa's setting, and infinite play may ask Last.fm for similar songs, and with a library of files only it asks for every refill, with the artist and title of the song and no sign-in (read in the code of Chilpa 0.1.6).

### Fixed

- The compilations a music server tore into one album per artist are found without a limit on the size of the library: the album list is shown at once and each compilation joins in as it becomes known, in small slices between screen updates, with the cursor staying on the album it was on (before, only the first 3000 songs were read, and the first list waited for them).
- A title with an emoji no longer moves the rest of its row by a column.
- A first start no longer shows a red line "the library could not be opened: this library has to be updated" now and then. Chilpa 0.1.6 starts a plugin thread that can open a new library at the same moment as the main program; the loser saw a half made library and left its refusal on the bottom line for good, although the library worked. The program now opens the library on its own thread before Chilpa starts any thread (#228).

### Removed

- The crate `chilpa-resume` (rules for starting again after a broken sound output): the program never used it, and Chilpa 0.1.6 ends a write that takes no audio with the reason instead of waiting for ever.

## [0.2.0] - 2026-12-25

The packages are on its [release page](https://github.com/chiltuipa/chiltuipa/releases/tag/v0.2.0); the first full release.

### Added

- A settings page (`:go settings`, or Ctrl+, where the terminal sends it) generated from Chilpa's own list of settings: every group with its settings, what each is now, a short explanation, and what a change does. `/` searches titles and explanations (Chilpa's own search), Up and Down move, Enter or Right changes the value (a toggle switches, a choice goes to the next one, a slider goes up by 5), Left goes back one choice or down 5 on a slider and does nothing on a toggle, Esc closes. A plain setting changes at once. A setting that touches playback or the output, that only applies after a restart, or that changes what the whole program shows or reaches (ratings, offline mode, the proxy, library protection) says so in the row and in the explanation, and the question that follows names the setting and the new value and says to press `y` to go on, any other key leaves it as it was. A maintenance button (Disconnect, Clear, Repair, Rescan) always asks first and names what it does. A setting this page cannot change says that, and a key or token is shown only as "set". The line under the list says "Changed" only when the setting reads back as asked and "Not saved" otherwise. New settings in Chilpa appear here with no change to chiltuipa. Part of #11 and #46.
- Stars and hearts of a track (#15): the keys `*` then `0` to `5` rate the track under the cursor (the one form that works in every keymap; `*` asks "0 to 5 stars, Esc cancels" on the notice line, Esc or any other key cancels it, and another key then acts as itself; in the letters keymap a lone digit is a shortcut, while the vi keymap takes digits as counts), or the one that plays when the cursor is not on a track; the same number again clears it. The rating shows as "3★" in track lists and as words ("3 stars · Favorite") beside the transport, a change is said in the notice line with the track's name (also for the like key), and the keys sheet lists the keys. The rating is Chilpa's own, kept through `chilpa-api`, never written into a music file, and hidden while Chilpa has ratings turned off. New core crate `chilpa-ratings` (scale and key rule, with property tests). New texts, not yet in the nine catalogs of Chilpa (they fall back to English): "Select a track to rate it", "Ratings are turned off in the settings", "Not a favorite", "0 to 5 stars, Esc cancels", "Set the rating; the same number again clears it", "The rating could not be saved", "The favorite could not be saved".
- The queue page can be edited: Alt+Up and Alt+Down move the row, d or Delete removes it, t plays it next, u undoes the last edit made on that queue, and the page shows how many songs the queue holds and how long they last. Only rows after the playing song can be edited; every key that does nothing says why. These keys are taken only when the keymap has no use for them, so next track (n) and volume (J, K) keep working on the queue page; the edit keys are therefore not n, J and K. A bare u no longer reaches the player's own undo (clear, replace), which stops playback.
- An outputs page (`:outputs`): every audio stack Chilpa lists, with what Chilpa itself says about it (its fidelity word and, for a stack that is not here, why), the outputs of each, and the one in use. Up and Down move, Enter uses the output under the cursor, Esc closes; the line at the top is the route Chilpa reports for the output in use. The page only repeats what the engine answers and claims nothing more. If Chilpa cannot list the outputs, or the output cannot be opened (for example it is held by another program), the message is in the bar. Part of #17.
- A plugins page (`:plugins`): every installed plugin with its version and whether it is on or off, and under the cursor what it says about itself and what it asks to be allowed to do. Up and Down move, Enter (or e) turns the plugin on after showing what it may do (y allows, n or Esc leaves it off) or turns it off when it is on, u removes it after a second yes, Esc closes. Both questions name the plugin and its id, pin their first line and their keys, scroll when the permissions do not fit, and take a yes only after the last line was shown, the question was on screen for half a second and no yes or no came just before it (a held key never counts). A window too small to ask, or a list cut for size, never allows. The page only asks Chilpa's plugin centre and repeats its answers; what a plugin is allowed to do is decided there. Installing from a catalog and the plugins' own settings pages come in later steps. Part of #20.
- `:lyrics` opens a page with the words of the song that plays. Lyrics with times follow the music: the sung line is marked with `>` and kept in view, and the page changes only when the line changes. Lyrics without times show as numbered text, and a translation in your language appears under each line. `:lyrics reject` and `:lyrics source` ask for other lyrics.
- Themes (#25): `:theme terminal | dark | light | high-contrast | none` sets the colors of the window and `theme = NAME` in `chiltuipa/config` keeps the choice. `terminal` (the default) uses the terminal's own colors and no background of its own; `dark`, `light` and `high-contrast` paint a background and colors whose contrast is measured in the tests (4.5:1 for dark and light, 7:1 for high contrast, text, dim text, accent, status colors and the chosen row), using only colors of the 256-color cube so a 256-color terminal shows the same as a true-color one; `none` uses bold, dim and reverse only, and `NO_COLOR` (or a terminal without color) forces it whatever is chosen. No state is shown by color alone: the words and signs on the screen are the same in every theme (a test compares them). New texts, not yet in the nine catalogs of Chilpa (they fall back to English): "Theme", "Choose the colors of the window", "Unknown theme {}; the themes are {}". Not measured: the terminal theme (the terminal's own 16 colors) and the dim, good, changed and bad styles on the chosen row. The color of a theme chosen in Chilpa no longer colors this window.
- `chilpa-remote`, the messages and frames of the control protocol of the player process (#38): JSON
  over length-prefixed frames, limits on frame, string, list and depth, the version rule, property
  tests and fuzz targets. The envelope is provisional until the player process ships. The state
  model and the mirror a window keeps (snapshot plus changes, stable item ids, stale answers, limits
  on every value a peer sends) are in the same crate, with property tests and two more fuzz targets.
  Nothing uses it yet (the socket and the player come in later changes).
- Property tests for the code that takes input from outside: hostile tag text, random keys, terminal answers, config files, cover pictures and command lines (`deep.yml` on every pull request, `nightly.yml` with 5000 cases). Two known faults in `ui::fit` are kept as ignored tests.
- A screen reader mode (#99, #100, #102, #103). It turns itself on when the desktop reports a screen reader; `--screen-reader on`, `CHILTUIPA_SCREEN_READER=on` or `screen_reader = on` in the config file turn it on over ssh and on a text console. Every page says the row you are on after each key, with the arrow keys and with `j` and `k`, the end of a list, messages, errors, play, pause and the volume as whole sentences, and no lines, bars or signs are read out. Without a screen reader nothing changes on the screen.
- The active tab is named (#101): the tab row shows it in brackets ("[Albums]") as well as in colour, and in the screen reader mode every key that changes the tab (next, previous, new, close, back, forward) says one sentence, "Tab Artists, 3 of 4". New text "Tab", not yet in the nine catalogs of Chilpa (falls back to English).
- CI job `drop-in` (advisory): our crates are copied into a clean Chilpa checkout at the pinned commit with `setup.sh`, built and tested there with Chilpa's own lints and `cargo deny` (only what our crates add), together and each crate alone. It runs on pushes to main, nightly, and on pull requests that touch the crates, patches or the job.
- Playlists (#12): the list of playlists (`:playlists`), one open, played from any track, `P` or the track menu adds the track or record under the cursor to a playlist (type to narrow the list, or type a new name to make one), `:playlist new NAME` or `c` makes one, `D` then `y` deletes one. The decisions are in the new crate `chilpa-playlists`; playlists are read and written through `chilpa-api` in Chilpa's own storage, with no format change and no write into music files. Not yet: rename, reorder, remove a track, import and export, and the playlists of music servers and plugins.
- A home page as the first page: the library's recently played albums, recently added albums and most played tracks, in the order and size Chilpa's own Home keeps (`ui.home.sections`, taken from Chilpa's settings at each start unless chiltuipa's own settings file sets it; never written), each section under a heading; Enter opens an album or plays a track, and the page asks Chilpa again after a play. Recently played playlists, sections of a source, the choice of view and the side bar are later slices of #40. New core crate `chilpa-home` (data only, reading the choice). The first page can be chosen: `start = home` or `start = albums` in chiltuipa's own settings file, or the command `:start home` or `:start albums`.
- The mouse ([#1](https://github.com/chiltuipa/chiltuipa/issues/1), first part, [#142](https://github.com/chiltuipa/chiltuipa/pull/142)): a click puts the cursor on a row, a second one on it opens or plays it, the wheel scrolls lists, a click on a tab opens it, a click on the progress line seeks. On the settings, outputs and plugins pages a click selects a row, a second one is Enter and the wheel moves; a question is answered with the keys only. Reporting is switched on only in the window and off on every way out, also while stopped (SIGTSTP). `:mouse on | off`, `--no-mouse` and `mouse = off` in the config file turn it off. New core crate `chilpa-mouse`.

### Changed

- The release check refuses a roadmap line that says "in review" or "next build", ticked or not, and a ticked line that names an open issue unless it is written `(part of [#N](link))`.
- CodeQL: pull requests that change no Rust file, manifest, lock file, patch, CodeQL config or workflow skip the Rust analysis; the required check `analyze (rust)` still reports. Pushes to main and the weekly run analyse everything.
- Release numbers: a release candidate tag `v0.2.0-rcN` builds as `0.2.0~rcN`, the tag `v0.2.0` as `0.2.0`, and builds after a release as `0.2.0.N`; repair releases are the tags `v0.2.1` and so on. The order is proved with rpm and dpkg and with a real `dnf upgrade` from 0.1.217.
- The application ID is now `io.github.chiltuipa.Chiltuipa` (it was `io.github.aclater.Chiltuipa`), because the project moves into the GitHub organisation chiltuipa after 0.2.0 and an ID cannot be changed later. This changes the desktop file, the icons, the metainfo (which lists the old ID under `provides` and `replaces`), the Flatpak and the name of the Flatpak bundle, and the desktop entry of the media controls. The rpm and deb update in place; Flatpak users remove the old one with `flatpak uninstall --user io.github.aclater.Chiltuipa` (see the guide, "Moving from the old Flatpak"). The command `chiltuipa`, the package name and the settings folders stay.
- The settings, outputs and plugins pages work as one ([#203](https://github.com/chiltuipa/chiltuipa/pull/203)): only one is open at a time, it is seen also when opened from the cover view, and it takes every key, so nothing in the list under it is played, rated or moved. Only the quit keys, the command line (`:`) and the keys sheet (`?`) work over it. Going to another tab or page closes it. The mouse works on these pages: a click selects a row, a second click is Enter, the wheel scrolls. The keys sheet names the keys of the queue and the plugins page, and the command line completes `outputs`, `plugins`, `lyrics reject` and `lyrics source`.

### Fixed

- Two findings of the screen reader bench (#103): a folder that cannot be added says why in words ("/nonexistent does not exist") and not "No such file or directory (os error 2)", and the keys sheet writes the arrows, Enter and Backspace as words ("Ctrl + Right") and not as symbols. The rest of #103 (words arriving in pieces, the status repeated after each key) needs the bench and stays open.
- A compilation a music server splits into one album per artist (files with neither an album-artist nor a compilation tag) is one album again, "Various Artists", in the album list, on its page (all songs in order, Enter plays, queue and play-all take them all) and in a search (#117). It is joined only when the parts share title, year and folder, have different artists, and their song numbers fill the gaps; nothing is written to the library or the server. The lasting cure is the tags `ALBUMARTIST=Various Artists` and `COMPILATION=1`. A list that holds only some of the parts (a filter, the albums of one artist) shows them as they are.
- The desktop file and the Flatpak metainfo name the product "Chiltuipa", and the media widget and lock screen now show the name "Chiltuipa" with a capital C when the desktop file cannot be found; the bus name stays `chiltuipa`.
- A rating or heart set by the desktop Chilpa while chiltuipa is open now shows within a few seconds, in the lists and beside the transport (#148). The marks were read again only after chiltuipa's own change; they are now read every 3 seconds and the window is drawn again only when a mark of the track rows near the cursor or of the playing track differs, so an idle window stays still. Clearing a rating with 0 keeps a row with 0 stars in Chilpa's table on purpose (a persisted clear, so a merge cannot bring an older rating back); it reads as unrated everywhere, so chiltuipa does the same and does not delete it.
- A terminal resize no longer swallows keys: keys typed while the program asks the terminal about its cell size are kept and handled, in order, instead of being thrown away.
  A paste that is still unfinished at the one second deadline is delivered as a paste, and its rest then arrives as keys.
- The page of an album whose songs have several artists, such as a compilation, shows the artist of each song in its row, in the same place and look as in the other lists (#204). An album by one artist looks as before. In a narrow window the artist keeps a third of the row and the title is cut to make room; under 24 columns only the title and length stay. The cursor row, which a screen reader reads, holds the artist too.
- The volume you left is the volume the next start has, shown and applied before the first sample, also when a song resumes (#208). It was lost at every start: chiltuipa keeps its own settings file and rebuilt it from Chilpa's, which it never writes, and the volume (Chilpa's own setting `playback.volume`) was not one of the keys it keeps; the mute is kept the same way. A first start takes the desktop's volume if Chilpa has one, otherwise it is full, as before, so the samples are unchanged until you turn it down; nothing plays by itself at the start. After the update the first start may be at full volume once more, because the older version kept none. A stored value that is not a whole number from 0 to 100 is replaced by 30 % and the line says so, never full volume. Where the volume is fixed (direct ALSA, native DSD, a receiver) nothing is changed and the stored value waits for the next output.

## 0.1.217, test version 5 (2026-12-24)

Built from commit abb8bce6; the packages are on its [release page](https://github.com/chiltuipa/chiltuipa/releases/tag/v0.1.217).

### Added

- A check that the roadmap is ticked with the code: `roadmap-check.sh` on every pull request (job `roadmap line ticked`, not a required check yet) and `roadmap-release.sh` for a release, with tests on saved examples.
- The sound that is calculated is measured in CI with [audioproof](https://github.com/dsd-toolbox/audioproof), against stored limits: DSD64 to PCM, and the volume below 100 % (#113). It measures the calculation, not a DAC or loudspeakers.

### Fixed

- Playing a track row, or queueing with the queue key, from a music server first checks that the
  server accepts a connection (1.5 s limit, off the key loop). A server that does not is named by
  the label you gave it, with "check it and try again". Source and search-hit rows are not checked.
  Chilpa still marks a server that came back as available only at its once-a-minute check, so the
  first Enter right after an outage can still be skipped; #10 stays open.
- The cursor now sits on the selected row in lists, so a screen reader follows Up and Down on the album list (#99); it is also a visible cursor in terminals that show one. `j`, `k` and Down at the end of a list are still not spoken. A test with ratatui's test backend checks where the cursor is.

- The lock screen and the media widget say chiltuipa, not Chilpa ([#109](https://github.com/chiltuipa/chiltuipa/issues/109)). The program starts its own media controls (`chilpa-media`, bus name `chiltuipa`, desktop entry `io.github.aclater.Chiltuipa`) and not Chilpa's. Chilpa's also kept the system awake while playing and could show a panel icon; the program no longer inhibits idle suspend while playing, and starts no tray icon and no portal. The rpm, deb and Flatpak install a desktop file and an icon under that desktop entry id (#125). The one run of `--upgrade-library` upgrades and ends; start chiltuipa again afterwards.

### Changed

- `app.rs` is now the `app/` module, one file for each part of the window; no change in behaviour.
- chiltuipa no longer asks Chilpa to show its window or to quit: both can run at the same time on
  Chilpa's own data folder, with settings of its own for tabs, keys and scans. An older Chilpa library is
  not upgraded unless `--upgrade-library` is given (it asks; Chilpa's own upgrade keeps a backup). A lock
  on the profile folder (a file lock, no session bus needed) replaces the check for a running Chilpa ([#56](https://github.com/chiltuipa/chiltuipa/issues/56)).

## 0.1.176, test version 4 (2026-12-24)

Every build is now `0.1.N`, N the number of commits (see [releasing](docs/releasing.md)); test version 4 is the build of the commit tagged `v0.1.176`, on its release page. x86_64 only.

### Fixed

- After `:add FOLDER` has been read, the bar says "Finished reading FOLDER: N files read, M unchanged" and is
  drawn at once, instead of keeping "Reading FOLDER" until a key was pressed (found by a long-running
  session; no issue).
- The help showed the letter keys in capitals ("M" for Mute), and typing that capital ran another
  action (the mini player), which this program does not have. Letters are listed as a terminal sends
  them, and the three actions that do not exist here (sidebar, open link, mini player) are not listed.
- The log file is opened in a private folder of the user, without following a link planted
  in its place; with no such folder chiltuipa asks for `--log FILE` instead of using the
  temporary folder (#58). A log or folder left open to others by an earlier version is closed
  (0600 and 0700).
- The Flatpak could not reach a music server, radio or a streaming plugin because it had no
  network permission. It has the network and the sound card reservation name now ([#45](https://github.com/chiltuipa/chiltuipa/issues/45)).
- Two or more `--add` options in one start add every folder, one after the other, not only the
  first (#44).

### Changed

- The log is now added to at each start and no longer replaced; there is no rotation, so delete it
  when it grows (#58).
- CI and packages are x86-64 only: the ARM64 test job and the aarch64 COPR build are dropped for now (ARM stays a later wish, #29).

### Added

- `chilpa-media`, a media control server (MPRIS) with a name, identity and desktop entry of its own,
  for the lock screen and media widget to show the program and not "Chilpa" (the crate and its test;
  using it in the program, the desktop file and the icon come next).
- `chilpa-resume`, the rules for saying who paused or ended playback and for starting again when
  the output broke (the rules only: showing the line in the window and starting the track again
  come in a later change) (#35).
- Contributing guide, security policy, architecture, test plan, release and dependency
  documents, and pull request and issue templates.
- One entry for the copies of a record across folders, nothing hidden: the album page shows each
  copy (#108). The core crate `chilpa-copies` has the written rule for the best copy; choosing a
  copy in the window is not done yet (part of #5, which stays open).
- Two discs of one album stay one copy, and a disc image beside its files is one copy (#84).
- A roadmap (`docs/roadmap.md`), kept up with every feature.
- Playing from streaming plugins such as Qobuz and Spotify (#33).

## 0.1.0 (first test versions)

The first prereleases, `v0.1.0-demo.2` and `v0.1.0-demo.3`, built on Chilpa 0.1.5 (commit
`13cd9b4b`). All packages are x86_64 only.
<!-- the tag names v0.1.0-demo.2 and v0.1.0-demo.3 are literal and stay -->

### Added

- A terminal frontend for Chilpa on `chilpa-api` alone: library, search, queue, playback, with
  vi keys by default and the keymap chosen in Chilpa if it is another.
- Album covers: kitty and iTerm2 protocols, sixel, and coloured characters (2x4, 2x2, 1x2) for
  terminals with no picture protocol. `--probe`, `--art cells` and `--art off`; `NO_COLOR` is
  respected.
- Packages: rpm (Fedora 45), deb (Debian 13, Ubuntu 24.04), Flatpak and a plain archive, with
  `SHA256SUMS` for the rpm, deb and Flatpak, and an install, run and remove check for each.
- `:add`, `--add` to add a music folder; arrow keys, quit commands, the key line (`:keyline off`)
  and `?` for all keys (test version 3).
- Records kept in one folder as several editions (a CD rip and a 24-bit copy) are told apart
  and not played twice.
- Copies of a record are told apart by their folder and by track and length: a set of discs
  in folders of their own is one copy, a disc image beside its files is one copy, two rips in
  one folder and format stay one record, as nothing says which song is whose (#5).
- A record the library keeps in several folders (a CD, a Japanese CD, an SACD and its image, a
  download) is one entry in the list (it says "5 folders") and in a search (without that note); its page shows
  the copies of every folder, one line each. A file as long as the whole disc is left out of the play-through of its copy and is a line of its own (#5, #88).

### Changed

- Renamed from `chilpa-tui` to `chiltuipa`. The rpm and deb replace the earlier package.
- README says what the program does and how it is tested.

### Fixed

- Packaging proof and recipe fixes found while building the first packages: rpm licence files,
  stripped binary, the Flatpak build inside a container.
