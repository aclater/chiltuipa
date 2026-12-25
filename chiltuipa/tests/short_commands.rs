//! A shortened command (#315): `:det` runs `:detach`, several that begin so are named and nothing runs, an
//! exact word wins, and a command that closes something is completed first and runs on the second Enter.

mod common;

use common::{app, turn};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

fn code(app: &mut chiltuipa::app::App, code: KeyCode) {
    app.key(KeyEvent::new(code, KeyModifiers::NONE));
}

fn line(app: &mut chiltuipa::app::App, text: &str) {
    code(app, KeyCode::Char(':'));
    for c in text.chars() {
        code(app, KeyCode::Char(c));
    }
    code(app, KeyCode::Enter);
}

#[test]
fn a_short_word_runs_the_only_command_that_begins_so_and_the_notice_says_which() {
    let _turn = turn();
    for typed in ["det", "deta", "detac"] {
        let mut app = app(false, false);
        line(&mut app, typed);
        assert!(app.detach, "{typed} ran :detach");
        assert!(app.command.is_none(), "{typed}: the line is closed");
        assert_eq!(app.notice, ":detach", "{typed}: the notice says which one ran");
    }
    let mut app = app(false, false);
    line(&mut app, "detach");
    assert!(app.detach && app.notice.is_empty(), "the whole word runs as it always did");
}

#[test]
fn several_that_begin_so_are_named_nothing_runs_and_the_typed_text_stays() {
    let _turn = turn();
    let mut app = app(false, false);
    line(&mut app, "pl");
    let line = app.command.as_ref().expect("the line stays open");
    assert!(!app.detach && line.error.is_empty(), "no command ran and no error: {:?}", line.error);
    assert_eq!(line.text, "pl");
    assert!(line.hint.contains("plugins") && line.hint.contains("playlist"), "{:?}", line.hint);
    assert!(line.hint.contains(", "), "the names are told apart: {:?}", line.hint);
}

#[test]
fn an_exact_word_wins_over_a_longer_one() {
    let _turn = turn();
    let mut app = app(false, false);
    line(&mut app, "q");
    assert!(app.quit, ":q is :q though :quit and :qa begin with it");
}

#[test]
fn a_command_that_closes_something_is_completed_in_the_line_and_the_second_enter_runs_it() {
    let _turn = turn();
    let mut app = app(false, false);
    line(&mut app, "tabc");
    assert_eq!(app.command.as_ref().map(|l| l.text.as_str()), Some("tabclose"), "completed, not run");
    code(&mut app, KeyCode::Enter);
    assert!(app.command.is_none(), "the second Enter ran it");
    let mut app = common::app(false, false);
    line(&mut app, "qui");
    assert!(!app.quit, "a short :quit does not quit");
    assert_eq!(app.command.as_ref().map(|l| l.text.as_str()), Some("quit"));
    code(&mut app, KeyCode::Enter);
    assert!(app.quit);
}
