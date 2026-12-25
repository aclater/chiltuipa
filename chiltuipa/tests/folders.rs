//! The folders page: the folders of the library, looking into one, playing from it, adding one, reading them again
//! and taking one out, which leaves every file where and as it was.

mod common;

use chiltuipa::app::{App, FolderLine};
use common::{app, settle, turn, wait};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use std::collections::BTreeMap;
use std::path::Path;

fn press(app: &mut App, keys: &str) {
    for c in keys.chars() {
        let code = match c { '\n' => KeyCode::Enter, '\u{1b}' => KeyCode::Esc, '<' => KeyCode::Left, c => KeyCode::Char(c) };
        app.key(KeyEvent::new(code, KeyModifiers::NONE));
    }
}

fn names(app: &App) -> Vec<String> {
    app.folders.as_ref().map(|page| page.lines.iter().map(|line| line.text(&app.api)).collect()).unwrap_or_default()
}

fn cursor(app: &App) -> String {
    app.folders.as_ref().map(|page| page.lines[page.cursor].text(&app.api)).unwrap_or_default()
}

/// Every file under `root` with its bytes and the time it was written.
fn files(root: &Path) -> BTreeMap<std::path::PathBuf, (Vec<u8>, std::time::SystemTime)> {
    let mut found = BTreeMap::new();
    for entry in std::fs::read_dir(root).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(files(&path));
        } else {
            found.insert(path.clone(), (std::fs::read(&path).unwrap(), entry.metadata().unwrap().modified().unwrap()));
        }
    }
    found
}

#[test]
fn folders_are_looked_through_added_read_again_and_taken_out_and_no_file_changes() {
    let turn = turn();
    let mut app = app(false, false);
    settle(&mut app, 100, 30);
    press(&mut app, "T");
    let screen = settle(&mut app, 100, 30);
    assert!(screen.contains("Library folders") && screen.contains("> ") && screen.contains("6 tracks"), "{screen}");
    // Into the folder, to the record's folder, and back by Left.
    press(&mut app, "\n");
    let screen = settle(&mut app, 100, 30);
    assert!(screen.contains("Anna Bell/") && names(&app).iter().any(|l| l.starts_with("夜の庭園/")), "{screen}");
    press(&mut app, "\n\n");
    let songs: Vec<String> = app.folders.as_ref().unwrap().lines.iter().filter_map(|l| if let FolderLine::Song(row) = l { Some(row.title.clone()) } else { None }).collect();
    assert_eq!(songs, ["Dew", "Gate", "Lark"]);
    // A song plays with the songs of its folder as the queue.
    press(&mut app, "j\n");
    wait(&mut app, "the second song plays", |app| app.now.playing && app.now.title == "Gate");
    assert_eq!((app.now.index, app.now.count), (1, 3));
    app.api.stop();
    press(&mut app, "<");
    assert!(app.folders.as_ref().unwrap().dir.ends_with("Anna Bell"));
    assert!(cursor(&app).starts_with("Morning Field/"), "the cursor is on the folder that was left");
    press(&mut app, "d");
    assert!(app.folders.as_ref().unwrap().notice.contains("Only a whole folder"), "a folder inside one cannot be taken out");
    press(&mut app, "<<");
    assert!(app.folders.as_ref().unwrap().dir.is_empty());

    // A second folder is added with a (the command line), read by Chilpa's scanner, and listed when done.
    let more = turn.join("more-music");
    common::many(&more, 3);
    let before = files(turn.as_path().join("music").as_path()).into_iter().chain(files(&more)).collect::<Vec<_>>();
    press(&mut app, "a");
    press(&mut app, &format!("{}\n", more.display()));
    assert!(app.notice.starts_with("Reading"), "{:?}", app.notice);
    // While the scan runs a second one is refused, and the facade's own words are shown.
    press(&mut app, "r");
    assert!(app.folders.as_ref().unwrap().notice.contains("already running"), "{:?}", app.folders.as_ref().unwrap().notice);
    wait(&mut app, "the scan", |a| a.notice.starts_with("Finished reading"));
    let screen = settle(&mut app, 100, 30);
    assert!(screen.contains("more-music") && screen.contains("3 tracks"), "the new folder is listed\n{screen}");
    // The whole library is read again, and its end is said.
    press(&mut app, "r");
    wait(&mut app, "the second reading", |a| a.notice.starts_with("The library was read again"));

    // Taking out asks; n and Escape keep it, and a held or an early y does nothing.
    let at = names(&app).iter().position(|l| l.contains("more-music")).unwrap();
    app.key(KeyEvent::new(KeyCode::Home, KeyModifiers::NONE));
    press(&mut app, &"j".repeat(at));
    for no in ["n", "\u{1b}"] {
        press(&mut app, "d");
        assert!(settle(&mut app, 100, 30).contains("Take this folder out of the library?"));
        press(&mut app, no);
        assert!(!app.asks() && names(&app).len() == 2, "{no:?} keeps it");
    }
    press(&mut app, "dy");
    assert!(app.asks() && names(&app).len() == 2, "a y typed before the question was on the screen is no answer");
    let narrow = settle(&mut app, 40, 20);
    assert!(narrow.contains("Take this folder") && narrow.contains("> more-music"), "{narrow}");
    app.key(KeyEvent::new_with_kind(KeyCode::Char('y'), KeyModifiers::NONE, KeyEventKind::Repeat));
    assert!(app.asks(), "a held key is no answer");
    settle(&mut app, 100, 30);
    press(&mut app, "y");
    assert!(!names(&app).iter().any(|l| l.contains("more-music")), "{:?}", names(&app));
    assert!(app.folders.as_ref().unwrap().notice.starts_with("Out of the library"), "{:?}", app.folders.as_ref().unwrap().notice);
    press(&mut app, "\u{1b}");
    assert!(app.folders.is_none());
    let list = settle(&mut app, 100, 30);
    assert!(!list.contains("Record 01"), "the albums are gone from the list\n{list}");
    let after = files(turn.as_path().join("music").as_path()).into_iter().chain(files(&more)).collect::<Vec<_>>();
    assert!(before == after, "a file was changed, moved or removed");
}

#[test]
fn the_key_opens_it_from_a_list_but_not_inside_a_sequence_or_what_is_typed() {
    let _turn = turn();
    let mut app = app(false, false);
    settle(&mut app, 100, 30);
    let tab = app.tabs.active();
    press(&mut app, "gt");
    assert_ne!(app.tabs.active(), tab);
    press(&mut app, "gT");
    assert!(app.folders.is_none() && app.tabs.active() == tab, "gT is the previous tab");
    press(&mut app, ":T");
    assert!(app.folders.is_none() && app.command.is_some(), "typed text");
    press(&mut app, "\u{1b}T");
    assert!(app.folders.is_some());
    press(&mut app, "\u{1b}:folders\n");
    assert!(app.folders.is_some(), "the command does the same");
}

#[test]
fn the_mouse_chooses_and_opens_and_never_answers() {
    let _turn = turn();
    let mut app = app(false, false);
    settle(&mut app, 100, 30);
    press(&mut app, "T\n");
    let screen = settle(&mut app, 100, 30);
    let row = screen.lines().position(|line| line.contains("> Anna Bell/")).expect("the first folder") as u16 + 1;
    let click = |app: &mut App| app.mouse(MouseEvent { kind: MouseEventKind::Down(MouseButton::Left), column: 6, row, modifiers: KeyModifiers::NONE });
    click(&mut app);
    assert!(cursor(&app).starts_with("夜の庭園/"), "{}", cursor(&app));
    click(&mut app);
    assert!(app.folders.as_ref().unwrap().dir.ends_with("夜の庭園"), "the second click opens it: {}", app.folders.as_ref().unwrap().dir);
    press(&mut app, "<<d");
    settle(&mut app, 100, 30);
    for _ in 0..3 {
        click(&mut app);
        settle(&mut app, 100, 30);
    }
    assert!(app.asks() && names(&app).len() == 1, "a click is no answer");
}

#[test]
fn a_reading_that_was_cut_off_does_not_lock_the_library_for_ever() {
    let turn = turn();
    let more = turn.join("cut-off");
    common::many(&more, 60);
    let mut first = app(false, false);
    settle(&mut first, 100, 30);
    press(&mut first, &format!(":add {}\n", more.display()));
    // The program ends in the middle of the reading.
    drop(first);
    let mut app = app(false, false);
    settle(&mut app, 100, 30);
    if !app.api.scan_status().can_resume {
        eprintln!("the reading was over before the program ended; nothing to see here");
        return;
    }
    let other = turn.join("other");
    common::many(&other, 1);
    press(&mut app, &format!(":add {}\n", other.display()));
    let screen = settle(&mut app, 160, 30);
    assert!(screen.contains("was cut off"), "{screen}");
    press(&mut app, "\u{1b}\u{1b}Tr");
    wait(&mut app, "the reading", |a| a.notice.starts_with("The library was read again"));
    assert!(names(&app).iter().any(|line| line.contains("cut-off") && line.contains("60 tracks")), "{:?}", names(&app));
}

#[test]
fn taking_out_a_folder_keeps_the_music_of_one_inside_it_that_is_in_the_library_too() {
    let turn = turn();
    let outer = turn.join("outer");
    common::many(&outer, 3);
    let mut app = app(false, false);
    settle(&mut app, 100, 30);
    // The inner one first, so that its song belongs to the outer one, which reads it last.
    for folder in [outer.join("Zed").join("Record 02"), outer.clone()] {
        press(&mut app, &format!(":add {}\n", folder.display()));
        wait(&mut app, "the scan", |a| a.notice.starts_with("Finished reading"));
    }
    press(&mut app, "T");
    let at = names(&app).iter().position(|line| line.starts_with("outer ")).expect("the outer folder");
    app.key(KeyEvent::new(KeyCode::Home, KeyModifiers::NONE));
    press(&mut app, &"j".repeat(at));
    press(&mut app, "d");
    settle(&mut app, 100, 30);
    press(&mut app, "y");
    wait(&mut app, "the inner folder is read again", |a| a.notice.starts_with("The library was read again"));
    settle(&mut app, 100, 30);
    assert!(names(&app).iter().any(|line| line.starts_with("Record 02 · 1 track")), "{:?}", names(&app));
    assert!(!names(&app).iter().any(|line| line.starts_with("outer ")), "{:?}", names(&app));
}
