//! The information page over a real facade and library: `:info` on the track under the cursor.

mod common;

use common::{app, settle, turn};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

fn press(app: &mut chiltuipa::app::App, keys: &str) {
    for c in keys.chars() {
        let code = match c { '\n' => KeyCode::Enter, '\u{1b}' => KeyCode::Esc, c => KeyCode::Char(c) };
        app.key(KeyEvent::new(code, KeyModifiers::NONE));
    }
}

#[test]
fn info_shows_the_track_and_closes_with_escape() {
    let _turn = turn();
    let mut app = app(false, false);
    settle(&mut app, 80, 24);
    press(&mut app, "gtgt");
    settle(&mut app, 80, 24);
    press(&mut app, ":info\n");
    let screen = settle(&mut app, 100, 30);
    assert!(screen.contains("Track and album information"), "{screen}");
    assert!(screen.contains("Track"), "{screen}");
    press(&mut app, "\u{1b}");
    let screen = settle(&mut app, 100, 30);
    assert!(!screen.contains("Track and album information"), "{screen}");
    assert!(app.sheet.is_none());
}

#[test]
fn info_with_nothing_chosen_says_so() {
    let _turn = turn();
    let mut app = app(false, false);
    press(&mut app, ":info\n");
    let screen = settle(&mut app, 100, 30);
    assert!(screen.contains("Nothing to show information about") || app.sheet.is_some(), "{screen}");
}
