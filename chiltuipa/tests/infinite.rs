//! Infinite play of Chilpa 0.1.6, as the command `:infinite` switches it and the transport line shows it.

mod common;

use common::{app, settle, turn};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

fn type_line(app: &mut chiltuipa::app::App, line: &str) {
    for c in line.chars() {
        app.key(KeyEvent::new(if c == '\n' { KeyCode::Enter } else { KeyCode::Char(c) }, KeyModifiers::NONE));
    }
}

#[test]
fn the_command_switches_infinite_play_and_the_line_under_the_player_says_so() {
    let _turn = turn();
    let mut app = app(false, false);
    assert!(!app.api.infinite());
    type_line(&mut app, ":infinite on\n");
    assert!(app.api.infinite());
    assert!(settle(&mut app, 100, 30).contains("infinite"), "the transport line names it");
    type_line(&mut app, ":infinite\n");
    assert!(!app.api.infinite(), "without a word it switches");
    type_line(&mut app, ":infinite off\n");
    assert!(!app.api.infinite());
    assert!(!settle(&mut app, 100, 30).contains("infinite"));
}
