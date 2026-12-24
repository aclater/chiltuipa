//! The lyrics page over a real facade and library: `:lyrics` opens, says there are none, closes.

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
fn lyrics_page_opens_with_nothing_playing_and_closes_with_escape() {
    let _turn = turn();
    let mut app = app(false, false);
    press(&mut app, ":lyrics\n");
    let screen = settle(&mut app, 100, 30);
    assert!(screen.contains("Lyrics") && screen.contains("Nothing is playing"), "{screen}");
    press(&mut app, "\u{1b}");
    let screen = settle(&mut app, 100, 30);
    assert!(!screen.contains("Nothing is playing"), "{screen}");
    assert!(app.sheet.is_none());
}

#[test]
fn asking_for_other_lyrics_with_none_shown_says_so() {
    let _turn = turn();
    let mut app = app(false, false);
    press(&mut app, ":lyrics reject\n");
    let screen = settle(&mut app, 100, 30);
    assert!(screen.contains("no other lyrics"), "{screen}");
}
