//! The music servers page against the real facade: it opens empty, takes an
//! address in the setup, shows what Chilpa says when nothing answers, never
//! shows a password, and closing it ends the setup. No server is needed: the
//! address is a local port nothing listens on.

mod common;

use chiltuipa::app::App;
use common::{app, settle, turn};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

fn press(app: &mut App, code: KeyCode) {
    app.key(KeyEvent::new(code, KeyModifiers::NONE));
}

fn type_in(app: &mut App, text: &str) {
    text.chars().for_each(|c| press(app, KeyCode::Char(c)));
}

fn open(app: &mut App) {
    app.run("commands.open", &serde_json::Value::Null);
    type_in(app, ":servers");
    press(app, KeyCode::Enter);
    assert!(app.servers_page.is_some(), "the servers page did not open");
}

#[test]
fn the_page_opens_empty_and_says_how_to_add_a_server() {
    let _turn = turn();
    let mut app = app(true, false);
    open(&mut app);
    let screen = settle(&mut app, 100, 24);
    assert!(screen.contains("Music servers") && screen.contains("No servers yet. Press a to add one."), "{screen}");
    press(&mut app, KeyCode::Esc);
    assert!(app.servers_page.is_none());
}

#[test]
fn an_address_nothing_answers_at_is_said_and_the_page_stays_on_the_address() {
    let _turn = turn();
    let mut app = app(true, false);
    open(&mut app);
    type_in(&mut app, "a1");
    type_in(&mut app, "http://127.0.0.1:9");
    let screen = settle(&mut app, 100, 24);
    assert!(screen.contains("Address of the server: http://127.0.0.1:9"), "{screen}");
    press(&mut app, KeyCode::Enter);
    common::wait(&mut app, "the answer for the address", |app| app.servers_page.as_ref().is_some_and(|p| !p.step.error.is_empty()));
    let screen = settle(&mut app, 100, 24);
    assert!(screen.contains("Address of the server:") && !screen.contains("User:"), "{screen}");
    let error = app.servers_page.as_ref().unwrap().step.error.clone();
    assert!(screen.contains(error.split_whitespace().next().unwrap()), "{screen}");
}

#[test]
fn closing_the_page_ends_the_setup_and_quit_chords_pass() {
    let _turn = turn();
    let mut app = app(true, false);
    open(&mut app);
    type_in(&mut app, "a2");
    assert_eq!(app.api.server_setup().step, "address");
    assert!(app.page_passes(&KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)));
    press(&mut app, KeyCode::Esc);
    assert!(app.servers_page.is_some(), "Esc in the setup goes back to the list");
    assert_eq!(app.api.server_setup().step, "idle");
    press(&mut app, KeyCode::Esc);
    assert!(app.servers_page.is_none());
}

#[test]
fn the_page_opens_over_the_immersive_view_and_a_held_key_answers_nothing() {
    use crossterm::event::{KeyEventKind, KeyEventState};
    let _turn = turn();
    let mut app = app(true, false);
    app.immersive = true;
    open(&mut app);
    assert!(!app.immersive, "the page would be drawn under the immersive view");
    let screen = settle(&mut app, 100, 24);
    assert!(screen.contains("Music servers"), "{screen}");
    assert!(!app.hints().contains(":q"), "{}", app.hints());
    let mut held = KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE);
    held.kind = KeyEventKind::Repeat;
    held.state = KeyEventState::NONE;
    app.key(held);
    assert_eq!(app.servers_page.as_ref().unwrap().keys(), "↑↓ move · a add · s sync · d turn off or on · x remove · Esc close");
}

#[test]
fn the_sync_notice_asks_and_claims_no_outcome() {
    assert_eq!(chiltuipa::app::asked_to_sync("Home"), "Asked to sync \"Home\".");
}

/// What was asked for with `:open` comes back while an address or a password is typed: it waits, so the page stays
/// and the next letters are not keys of the list under it.
#[test]
fn what_arrives_by_itself_waits_while_something_is_typed() {
    let turn = turn();
    let mut app = app(false, false);
    app.open_paths(&[turn.join("music/Anna Bell/Morning Field/1 Dew.wav")]);
    open(&mut app);
    type_in(&mut app, "a1http");
    let until = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while std::time::Instant::now() < until {
        app.tick();
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert_eq!(app.servers_page.as_ref().map(|p| p.field.as_str()), Some("http"));
    // Colon, question mark and the letters of the lists are text here.
    type_in(&mut app, "://q?");
    assert_eq!(app.servers_page.as_ref().map(|p| p.field.as_str()), Some("http://q?"));
    assert!(app.command.is_none() && app.sheet.is_none());
    press(&mut app, KeyCode::Esc);
    common::wait(&mut app, "the file opens after the setup", |app| app.notice == "Opened Dew, one track");
    assert!(app.servers_page.is_none());
}

/// Another page takes the place of this one: the setup ends, as with Escape.
#[test]
fn another_page_ends_the_setup() {
    let _turn = turn();
    let mut app = app(true, false);
    open(&mut app);
    type_in(&mut app, "a2");
    assert_eq!(app.api.server_setup().step, "address");
    app.open_settings();
    assert!(app.servers_page.is_none());
    assert_eq!(app.api.server_setup().step, "idle");
}
