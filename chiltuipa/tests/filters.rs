//! The page of genres and saved filters: choosing a genre, saving a filter under a name, opening it again, deleting it.

mod common;

use chiltuipa::app::{App, PickerEntry};
use common::{app, settle, turn_with, wait};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::path::Path;

fn press(app: &mut App, keys: &str) {
    for c in keys.chars() {
        let code = match c { '\n' => KeyCode::Enter, '\u{1b}' => KeyCode::Esc, c => KeyCode::Char(c) };
        app.key(KeyEvent::new(code, KeyModifiers::NONE));
    }
}

/// Two songs of a genre the rest of the library does not have.
fn jazz(root: &Path) {
    let folder = root.join("Night Trio").join("Blue Hour");
    std::fs::create_dir_all(&folder).unwrap();
    for (n, title) in ["Smoke", "Velvet"].iter().enumerate() {
        let tags = [("TIT2", *title), ("TPE1", "Night Trio"), ("TPE2", "Night Trio"), ("TALB", "Blue Hour"), ("TCON", "Jazz")];
        common::wav(&folder.join(format!("{} {title}.wav", n + 1)), 30, &tags);
    }
}

fn lines(app: &App) -> Vec<String> {
    app.picker.as_ref().map(|p| p.entries.iter().map(PickerEntry::text).collect()).unwrap_or_default()
}

#[test]
fn a_genre_filters_the_library_and_a_filter_is_saved_opened_and_deleted() {
    let _turn = turn_with(jazz);
    let mut app = app(false, false);
    press(&mut app, "F");
    let screen = settle(&mut app, 100, 30);
    assert!(screen.contains("Genres and saved filters") && screen.contains("> Jazz (2)"), "{screen}");
    assert!(screen.contains("Genres") && screen.contains("No saved filters yet"), "{screen}");
    assert_eq!(app.picker.as_ref().unwrap().entries[app.picker.as_ref().unwrap().cursor], PickerEntry::Genre { name: "Jazz".into(), count: 2 });
    // The genre is chosen: only its record is left.
    press(&mut app, "\n");
    let screen = settle(&mut app, 100, 30);
    assert!(app.picker.is_none() && app.filter_text == "genre:\"Jazz\"", "{:?}", app.filter_text);
    assert!(screen.contains("Blue Hour") && !screen.contains("Morning Field"), "{screen}");
    // Keep it under a name, and open it again from another filter.
    press(&mut app, ":savefilter Night jazz\n");
    assert!(app.notice.contains("Night jazz"), "{}", app.notice);
    press(&mut app, ":filter genre:nothingatall\n");
    settle(&mut app, 100, 30);
    press(&mut app, "F");
    let screen = settle(&mut app, 100, 30);
    assert!(screen.contains("> Night jazz"), "the saved filter comes first and holds the cursor\n{screen}");
    assert!(lines(&app).iter().any(|l| l == "Night jazz"));
    press(&mut app, "\n");
    wait(&mut app, "the filter", |a| a.filter_text == "genre:\"Jazz\"");
    assert!(settle(&mut app, 100, 30).contains("Blue Hour"));
    // Deleting asks first: one d changes nothing, the second removes it.
    press(&mut app, "Fd");
    assert!(lines(&app).iter().any(|l| l == "Night jazz") && app.notice.contains("Night jazz"), "{}", app.notice);
    press(&mut app, "d");
    assert!(!lines(&app).iter().any(|l| l == "Night jazz"));
    // Escape closes, and a name is needed.
    press(&mut app, "\u{1b}");
    assert!(app.picker.is_none());
    press(&mut app, ":savefilter \n");
    assert!(app.command.as_ref().is_some_and(|c| !c.error.is_empty()));
}
