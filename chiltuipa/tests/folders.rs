//! The folders page: the folders of the library, browsing into one, adding a folder, a refused rescan, and forgetting a folder.

mod common;

use chiltuipa::app::{App, FolderLine};
use common::{app, settle, turn, wait};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

fn press(app: &mut App, keys: &str) {
    for c in keys.chars() {
        let code = match c { '\n' => KeyCode::Enter, '\u{1b}' => KeyCode::Esc, '<' => KeyCode::Left, c => KeyCode::Char(c) };
        app.key(KeyEvent::new(code, KeyModifiers::NONE));
    }
}

fn names(app: &App) -> Vec<String> {
    app.folders.as_ref().map(|f| f.lines.iter().map(|l| l.text(&app.api)).collect()).unwrap_or_default()
}

#[test]
fn folders_are_listed_browsed_added_and_forgotten() {
    let turn = turn();
    let mut app = app(false, false);
    press(&mut app, "O");
    let screen = settle(&mut app, 100, 30);
    assert!(screen.contains("Library folders") && screen.contains("> ") && screen.contains("6 tracks"), "{screen}");
    // Into the folder, to the record's folder, and back by Left.
    press(&mut app, "\n");
    let screen = settle(&mut app, 100, 30);
    assert!(screen.contains("Anna Bell/") && names(&app).iter().any(|l| l.starts_with("夜の庭園/")), "{screen}");
    press(&mut app, "\n");
    assert!(names(&app).iter().any(|l| l.starts_with("Morning Field/")), "{:?}", names(&app));
    press(&mut app, "\n");
    let songs: Vec<String> = app.folders.as_ref().unwrap().lines.iter().filter_map(|l| if let FolderLine::Song { title, .. } = l { Some(title.clone()) } else { None }).collect();
    assert_eq!(songs, ["Dew", "Gate", "Lark"]);
    press(&mut app, "<<");
    assert!(app.folders.as_ref().unwrap().dir.ends_with("Anna Bell"), "{:?}", app.folders.as_ref().unwrap().dir);
    assert!(names(&app)[app.folders.as_ref().unwrap().cursor].starts_with("Morning Field/"), "the cursor is on the folder left");
    press(&mut app, "<<");
    assert!(app.folders.as_ref().unwrap().dir.is_empty());
    // A second folder is added with a (the command line), read by Chilpa's scanner, and listed when done.
    let more = turn.join("more-music");
    common::library(&more);
    press(&mut app, "a");
    press(&mut app, &format!("{}\n", more.display()));
    assert!(app.command.is_some() || app.notice.starts_with("Reading"), "{:?}", app.notice);
    // While the scan runs a second one is refused, and the facade's own words are shown.
    press(&mut app, "r");
    assert!(app.notice.contains("already running"), "{:?}", app.notice);
    wait(&mut app, "the scan", |a| a.notice.starts_with("Finished reading"));
    let screen = settle(&mut app, 100, 30);
    assert!(screen.contains("more-music"), "the new folder is listed\n{screen}");
    // Forgetting asks first; the second d does it, and the music stays on disk.
    let at = names(&app).iter().position(|l| l.contains("more-music")).unwrap();
    press(&mut app, &"j".repeat(at));
    press(&mut app, "d");
    assert!(names(&app).iter().any(|l| l.contains("more-music")) && app.notice.contains("more-music"), "{:?}", app.notice);
    press(&mut app, "d");
    assert!(!names(&app).iter().any(|l| l.contains("more-music")), "{:?}", names(&app));
    assert!(more.is_dir() && more.join("Anna Bell").is_dir(), "nothing on disk is removed");
    press(&mut app, "\u{1b}");
    assert!(app.folders.is_none());
}
