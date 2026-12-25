//! `:play WORDS` and `--play WORDS`: words to music without end, on the real facade and a small library.

mod common;

use chiltuipa::app::play_words::{understand, Outcome};
use chiltuipa::app::App;
use common::{app, settle, playable_wav, turn_with, wait};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::path::Path;

/// Hip-Hop and Hip Hop/Rap with Christmas in a title or an album, 25 jazz songs, a song and an artist named
/// Mountain, an album and a song that both hold "queen", three songs of a Christmas choir, and a song with no genre.
fn music(root: &Path) {
    let song = |artist: &str, album: &str, title: &str, genre: &str| {
        let folder = root.join(artist).join(album);
        std::fs::create_dir_all(&folder).unwrap();
        let mut tags = vec![("TIT2", title), ("TPE1", artist), ("TPE2", artist), ("TALB", album), ("TRCK", "1")];
        if !genre.is_empty() {
            tags.push(("TCON", genre));
        }
        playable_wav(&folder.join(format!("{title}.wav")), &tags);
    };
    for (title, genre) in [("Frost Christmas Beat", "Hip-Hop"), ("Snow Day", "Hip-Hop"), ("Christmas Rap", "Hip Hop/Rap"), ("Sleigh Ride", "Hip Hop/Rap")] {
        song("Rhyme Co", "Beats", title, genre);
    }
    song("Beat Crew", "Christmas Remix", "Jingle", "Hip-Hop");
    for n in 1..=25 {
        song("Jazz Quintet", "Blue Room", &format!("Blue {n:02}"), "Jazz");
    }
    song("Mountain", "Climbing", "Mississippi Queen", "Rock");
    song("Anne Lace", "Queen Anne", "Tea", "Folk");
    for title in ["Christmas Eve", "Christmas Star", "Christmas Bells"] {
        song("Carol Choir", "Winter", title, "");
    }
}

fn press(app: &mut App, keys: &str) {
    for c in keys.chars() {
        app.key(KeyEvent::new(if c == '\n' { KeyCode::Enter } else { KeyCode::Char(c) }, KeyModifiers::NONE));
    }
}

fn theme_line(app: &mut App, words: &str, wider: bool) -> String {
    match understand(&mut app.api, words, wider) {
        Outcome::Theme(theme) => theme.line().to_string(),
        Outcome::Seed { label, .. } => format!("seed {label}"),
        Outcome::Ask(options) => format!("ask {}", options.iter().map(|c| c.label.as_str()).collect::<Vec<_>>().join(" | ")),
        Outcome::Nothing(why) => format!("nothing {why}"),
    }
}

fn smart_names(app: &mut App) -> Vec<String> {
    let lists: Vec<serde_json::Value> = serde_json::from_str(&app.api.smart_lists_json()).unwrap();
    lists.iter().map(|l| l["name"].as_str().unwrap().to_string()).collect()
}

#[test]
fn the_words_become_one_line_one_smart_playlist_and_music_that_plays() {
    let _turn = turn_with(music);
    let mut app = app(true, false);
    press(&mut app, ":play hip hop christmas\n");
    let screen = settle(&mut app, 80, 24);
    assert_eq!(app.notice, "Hip-Hop + \"christmas\": 3 songs, 1 min. They repeat soon");
    assert!(screen.contains("Hip-Hop + \"christmas\": 3 songs"), "{screen}");
    wait(&mut app, "it plays", |app| app.now.playing);
    println!("{screen}");
    // The same words again use the same smart playlist.
    press(&mut app, ":play hip hop christmas\n");
    assert_eq!(smart_names(&mut app).iter().filter(|n| *n == "Play: hip hop christmas").count(), 1);
    let lists: Vec<serde_json::Value> = serde_json::from_str(&app.api.smart_lists_json()).unwrap();
    assert_eq!(lists[0]["description"], "Made by chiltuipa --play");
    // --wider keeps the words alone (never the whole genre).
    let wider = theme_line(&mut app, "hip hop christmas", true);
    assert!(wider.starts_with("\"christmas\": 6 songs, ") && wider.ends_with("without end"), "{wider}");
    assert!(smart_names(&mut app).contains(&"Play: hip hop christmas (wider)".to_string()));
}

#[test]
fn every_spelling_of_a_genre_is_the_same_music() {
    let _turn = turn_with(music);
    let mut app = app(true, false);
    for words in ["Hip-Hop", "hip hop", "HipHop", "HIP  HOP"] {
        let line = theme_line(&mut app, words, false);
        assert!(line.starts_with("Hip-Hop: 5 songs, "), "{words}: {line}");
    }
    let line = theme_line(&mut app, "Hip Hop/Rap", false);
    assert!(line.starts_with("Hip Hop/Rap: 2 songs, "), "{line}");
}

#[test]
fn a_broad_genre_says_without_end_and_christmas_words_find_christmas_music() {
    let _turn = turn_with(music);
    let mut app = app(true, false);
    assert_eq!(theme_line(&mut app, "jazz", false), "Jazz: 25 songs, 1 min, without end");
    // No genre of that name: the words are in the titles and albums, at any time of the year.
    assert_eq!(theme_line(&mut app, "christmas", false), "\"christmas\": 6 songs, 1 min. They repeat soon");
}

#[test]
fn one_song_album_or_artist_is_a_seed_several_meanings_are_asked() {
    let _turn = turn_with(music);
    let mut app = app(true, false);
    assert_eq!(theme_line(&mut app, "mississippi", false), "seed mississippi");
    assert_eq!(theme_line(&mut app, "mountain", false), "seed Mountain");
    assert_eq!(theme_line(&mut app, "queen", false), "ask album Queen Anne | song Mississippi Queen");
    press(&mut app, ":play mountain\n");
    settle(&mut app, 80, 24);
    assert!(app.tabs.current().key.starts_with("mix:"), "{:?}", app.tabs.current());
    // The question: one line, keys; a number chooses, any other key leaves it.
    press(&mut app, ":play queen\n");
    let asked = settle(&mut app, 80, 24);
    assert!(asked.contains("Which one? 1 album Queen Anne · 2 song Mississippi Queen · Esc cancels"), "{asked}");
    press(&mut app, "x");
    assert_eq!(app.notice, "Nothing was started");
    press(&mut app, ":play queen\n2");
    settle(&mut app, 80, 24);
    assert!(app.tabs.current().key.starts_with("mix:"), "{:?}", app.tabs.current());
}

#[test]
fn nothing_that_fits_starts_nothing_and_names_the_nearest_genres() {
    let _turn = turn_with(music);
    let mut app = app(true, false);
    assert_eq!(theme_line(&mut app, "jazzz", false), "nothing Nothing fits \"jazzz\". Nearest genres: Jazz");
    assert_eq!(theme_line(&mut app, "hip hop zebra", false), "nothing Nothing fits Hip-Hop + \"zebra\": no song has all of it");
    assert!(theme_line(&mut app, "   ", false).starts_with("nothing Say what to play"));
    press(&mut app, ":play qqqqqqqq\n");
    assert!(!app.now.playing && app.command.as_ref().is_some_and(|c| c.error.starts_with("Nothing fits")), "{:?}", app.command.as_ref().map(|c| c.error.clone()));
    assert!(!smart_names(&mut app).iter().any(|n| n.contains("qqqq")), "nothing was kept");
}

#[test]
fn it_plays_without_end_on_the_theme_and_no_song_comes_before_all_were_played() {
    let _turn = turn_with(music);
    let mut app = app(true, false);
    press(&mut app, ":play jazz\n");
    wait(&mut app, "it plays", |app| app.now.playing);
    let mut heard: Vec<String> = Vec::new();
    for _ in 0..60 {
        heard.push(app.now.path.clone());
        app.api.next_track();
        wait(&mut app, "the next song", |app| !app.now.path.is_empty() && app.now.path != *heard.last().unwrap());
    }
    assert!(heard.iter().all(|p| p.contains("Jazz Quintet")), "off the theme: {heard:?}");
    for round in heard.chunks(25).take(2) {
        let mut once: Vec<&String> = round.iter().collect();
        once.sort();
        once.dedup();
        assert_eq!(once.len(), 25, "a song came twice before all were played");
    }
    // Another song than ours ends the endless play: nothing more is queued by it.
    press(&mut app, ":play hip hop\n");
    wait(&mut app, "it takes over", |app| app.now.path.contains("Rhyme Co") || app.now.path.contains("Beat Crew"));
}

#[test]
fn files_named_like_options_stay_files_and_wrong_use_is_refused_before_anything_starts() {
    let run = |args: &[&str]| {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_chiltuipa")).args(args).stdin(std::process::Stdio::null()).output().unwrap();
        (out.status.code(), String::from_utf8_lossy(&out.stderr).into_owned())
    };
    // After "--" a name that looks like an option is a file (here one that is not there), never the option.
    assert_eq!(run(&["--", "--play"]), (Some(2), "That file or folder is not there: --play\n".to_string()));
    assert_eq!(run(&["--play"]).0, Some(2));
    let (code, said) = run(&["--play", "jazz", "song.flac"]);
    assert_eq!((code, said.starts_with("--play takes words, not files")), (Some(2), true), "{said}");
    assert!(run(&["--wider"]).1.starts_with("--wider goes with --play"));
}

/// The program in a pseudo-terminal, as the listener meets it (screens print with `--nocapture`).
#[test]
fn in_the_program_the_words_play_the_question_waits_and_nothing_that_fits_ends_with_an_error_code() {
    use std::process::Command;
    use std::time::{Duration, Instant};
    let turn = turn_with(music);
    let root = turn.clone();
    let socket = root.join("tmux-words");
    let tmux = |args: &[&str]| Command::new("tmux").arg("-S").arg(&socket).args(args).output().expect("tmux is needed for this test");
    let wait = |session: &str, word: &str| {
        let until = Instant::now() + Duration::from_secs(40);
        loop {
            let screen = String::from_utf8_lossy(&tmux(&["capture-pane", "-p", "-t", session]).stdout).into_owned();
            if screen.contains(word) {
                println!("--- {word:?}\n{screen}");
                return;
            }
            assert!(Instant::now() < until, "{word:?} never came:\n{screen}");
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let program = |args: &str| format!(
        "env -u DISPLAY -u WAYLAND_DISPLAY DBUS_SESSION_BUS_ADDRESS=unix:path=/dev/null CHILPA_DEV=1 CHILPA_CAPTURE_REALTIME=1 XDG_CONFIG_HOME={0}/config XDG_DATA_HOME={0}/data XDG_CACHE_HOME={0}/cache {1} {args}",
        root.display(), env!("CARGO_BIN_EXE_chiltuipa")
    );
    let started = tmux(&["-f", "/dev/null", "new-session", "-d", "-s", "words", "-x", "80", "-y", "24", &program("--play 'hip hop christmas'")]);
    assert!(started.status.success(), "{}", String::from_utf8_lossy(&started.stderr));
    wait("words", "Hip-Hop + \"christmas\": 3 songs");
    wait("words", "▶");
    assert!(tmux(&["send-keys", "-t", "words", ":", "play queen", "Enter"]).status.success());
    wait("words", "Which one? 1 album Queen Anne · 2 song Mississippi Queen · Esc cancels");
    assert!(tmux(&["send-keys", "-t", "words", "Escape"]).status.success());
    wait("words", "Nothing was started");
    // Nothing fits (the first program is closed first: one program to a profile): the shell gets the words and an error code, no window opens.
    assert!(tmux(&["kill-session", "-t", "words"]).status.success());
    std::thread::sleep(Duration::from_millis(1500));
    let ended = tmux(&["new-session", "-d", "-s", "none", "-x", "80", "-y", "24", &format!("{}; echo exit=$?; sleep 20", program("--play 'jazzz'"))]);
    assert!(ended.status.success());
    wait("none", "Nearest genres: Jazz");
    wait("none", "exit=3");
    let _ = tmux(&["kill-server"]);
}

/// Numbers on a big real library, run by hand: `CHILTUIPA_REAL_WORDS="a|b|c"` and the profile of a copy in the
/// environment (see docs/test-plan.md). It prints kinds, counts and times only, never a name.
#[test]
#[ignore = "needs a big library of its own"]
fn real_library_numbers() {
    use std::time::Instant;
    let Ok(words) = std::env::var("CHILTUIPA_REAL_WORDS") else { return };
    // CHILTUIPA_REAL_LIST="a name|a search": a playlist of that name is made in the profile (a copy) from the songs
    // the search finds, before the words are read.
    if let Some(spec) = std::env::var("CHILTUIPA_REAL_LIST").ok().filter(|s| !s.is_empty()) {
        let (name, search) = spec.split_once('|').expect("name|search");
        let mut api = chilpa_api::Chilpa::new();
        let _ = api.stats();
        let paths: Vec<String> = api.reader().unwrap().find(search, 100).tracks.iter().map(|t| t.path.clone()).collect();
        let id = api.create_playlist(name).expect("a playlist");
        println!("REAL list made with {} songs", api.add_to_playlist(id, &paths));
        chilpa_api::settle_preferences(std::time::Duration::from_secs(10));
    }
    for typed in words.split('|') {
        let mut api = chilpa_api::Chilpa::new();
        api.use_output("file:capture", false);
        let _ = api.stats();
        let started = Instant::now();
        let outcome = understand(&mut api, typed, false);
        let first = started.elapsed();
        let (kind, count) = match &outcome {
            Outcome::Theme(theme) => ("theme", theme.line().split(':').nth(1).unwrap_or("").split(' ').nth(1).unwrap_or("?").to_string()),
            Outcome::Seed { .. } => ("seed", String::new()),
            Outcome::Ask(options) => ("ask", options.len().to_string()),
            Outcome::Nothing(why) => ("nothing", why.chars().filter(|c| c.is_ascii_digit() || *c == ' ').collect::<String>().split_whitespace().collect::<Vec<_>>().join(",")),
        };
        println!("REAL words={} kind={kind} n={count} first_line_ms={}", typed.split_whitespace().count(), first.as_millis());
        if let Outcome::Theme(_) = outcome {
            let mut app = App::new(api, common::terminal(true, false), true);
            let begun = Instant::now();
            app.play_begin(outcome);
            let begin = begun.elapsed();
            while !app.now.playing {
                app.tick();
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            println!("REAL   until playing_ms={}", started.elapsed().as_millis());
            let (mut heard, mut slowest) = (std::collections::HashSet::new(), 0u128);
            for _ in 0..40 {
                let before = app.now.path.clone();
                app.api.next_track();
                // Only the program's own tick counts (the refill is in it), not the wait for the player.
                while app.now.path.is_empty() || app.now.path == before {
                    app.tick();
                    let started = Instant::now();
                    app.play_tick();
                    slowest = slowest.max(started.elapsed().as_micros());
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                heard.insert(app.now.path.clone());
            }
            println!("REAL   start_ms={} 40 skips, {} different songs, slowest play_tick_us={slowest}", begin.as_millis(), heard.len());
        }
    }
}
