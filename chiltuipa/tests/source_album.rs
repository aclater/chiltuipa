//! A record that a source found opens at once, but its songs come later (#242). The page says that it
//! waits, shows the songs by itself with the cursor on the first, and says in words when the source
//! fails. Nothing here plays a sound.

mod common;

use chiltuipa::app::{App, Item};
use common::{app, text, turn};
use ratatui::backend::TestBackend;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

const ID: &str = "com.test.lateness";

/// A source that finds one record and answers the question for its songs after `delay` seconds, with
/// `answer` (a JSON-RPC member: `"result":...` or `"error":...`).
fn plugin(delay: &str, answer: &str) {
    let folder = chilpa_api::Chilpa::plugins_dir().join(ID);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("manifest.json"), format!(r#"{{"id":"{ID}","name":"Late fixture","version":"0.1.0","api_version":1,"kind":"source","runtime":"process","capabilities":[{{"type":"register_source"}},{{"type":"register_panel"}}]}}"#)).unwrap();
    let script = format!(r##"#!/usr/bin/bash
while IFS= read -r line; do
 id=$(printf '%s' "$line" | sed -E 's/.*"id":([0-9]+).*/\1/')
 method=$(printf '%s' "$line" | sed -E 's/.*"method":"([^"]*)".*/\1/')
 member=''
 case "$method" in
 initialize) member='"result":{{"protocol":1,"capabilities":{{"search":true,"pages":true,"audio":true}},"name":"Late fixture"}}' ;;
 search) member='"result":{{"albums":[{{"kind":"album","ref":"album:late","title":"Fixture Record","artist":"Fixture Band"}}]}}' ;;
 album.get) sleep {delay}; member='{answer}' ;;
 *) member='"result":{{}}' ;;
 esac
 printf '{{"jsonrpc":"2.0","id":%s,%s}}\n' "$id" "$member"
done
"##);
    std::fs::write(folder.join("plugin"), script).unwrap();
    std::fs::set_permissions(folder.join("plugin"), std::fs::Permissions::from_mode(0o755)).unwrap();
}

const SONGS: &str = r#""result":{"album":{"kind":"album","ref":"album:late","title":"Fixture Record","artist":"Fixture Band"},"tracks":[{"kind":"track","ref":"track:one","title":"Late Song","artist":"Fixture Band","album":"Fixture Record","duration_ms":30000},{"kind":"track","ref":"track:two","title":"Later Song","artist":"Fixture Band","album":"Fixture Record","duration_ms":30000}]}"#;
const NONE: &str = r#""result":{"album":{"kind":"album","ref":"album:late","title":"Fixture Record","artist":"Fixture Band"},"tracks":[]}"#;
const FAILS: &str = r#""error":{"code":-32000,"message":"the shelf is locked"}"#;

/// One tick and one drawn frame, without waiting for what is on its way (what `settle` does).
fn settle(app: &mut App, width: u16, height: u16) -> String {
    let mut screen = ratatui::Terminal::new(TestBackend::new(width, height)).unwrap();
    app.tick();
    screen.draw(|frame| chiltuipa::ui::draw(frame, app)).unwrap();
    text(screen.backend())
}

fn press(app: &mut App, code: KeyCode) {
    app.key(KeyEvent::new(code, KeyModifiers::NONE));
}

/// The search found the record; false when the plugin sandbox is not available here.
fn found(app: &mut App) -> bool {
    app.api.load_plugins();
    app.api.approve_plugin(ID);
    if app.api.plugins().iter().any(|p| p.id == ID && p.state == "unavailable") {
        let why = app.api.plugins().iter().find(|p| p.id == ID).map(|p| p.problem.clone()).unwrap_or_default();
        assert!(std::env::var_os("CI").is_none(), "the plugin sandbox is not available in CI: {why}");
        eprintln!("skipped: the plugin sandbox is not available here: {why}");
        return false;
    }
    for c in "/fixture\n".chars() {
        press(app, if c == '\n' { KeyCode::Enter } else { KeyCode::Char(c) });
    }
    until(app, 15, "the record in the search", |s| s.contains("Fixture Record"));
    press(app, KeyCode::Home);
    for _ in 0..40 {
        let at = app.page().cursor;
        if matches!(app.item(at), Some(Item::Source { title, .. }) if title == "Fixture Record") {
            return true;
        }
        press(app, KeyCode::Down);
    }
    panic!("the record is not among the rows");
}

fn until(app: &mut App, seconds: u64, what: &str, done: impl Fn(&str) -> bool) -> String {
    let end = Instant::now() + Duration::from_secs(seconds);
    loop {
        let screen = settle(app, 100, 30);
        if done(&screen) {
            return screen;
        }
        assert!(Instant::now() < end, "{what} never came\n{screen}");
        std::thread::sleep(Duration::from_millis(30));
    }
}

#[test]
fn a_record_whose_songs_come_late_says_so_and_then_shows_them() {
    late_songs_with(KeyCode::Enter);
}

#[test]
fn the_right_arrow_opens_such_a_record_the_same_way() {
    late_songs_with(KeyCode::Right);
}

fn late_songs_with(key: KeyCode) {
    let _turn = turn();
    plugin("2", SONGS);
    let mut app = app(true, false);
    if !found(&mut app) {
        return;
    }
    press(&mut app, key);
    assert_eq!(app.tabs.current().screen, chilpa_api::navigation::Screen::Album);
    let screen = settle(&mut app, 100, 30);
    assert!(screen.contains("Reading the songs from Late fixture"), "the page does not say that it waits\n{screen}");
    assert!(!screen.contains("Nothing here"), "{screen}");
    // The songs come by themselves, with the cursor on the first.
    let screen = until(&mut app, 20, "the songs", |s| s.contains("Late Song"));
    assert!(screen.contains("Later Song") && !screen.contains("Reading the songs"), "{screen}");
    let at = app.page().cursor;
    assert!(matches!(app.item(at), Some(Item::Track { row, .. }) if row.title == "Late Song"), "the cursor is not on the first song");
}

#[test]
fn a_source_that_fails_is_named_in_words_and_the_page_is_not_empty() {
    let _turn = turn();
    plugin("1", FAILS);
    let mut app = app(true, false);
    if !found(&mut app) {
        return;
    }
    press(&mut app, KeyCode::Enter);
    let screen = until(&mut app, 20, "the failure", |s| s.contains("could not give the songs"));
    assert!(screen.contains("Late fixture could not give the songs"), "{screen}");
    assert!(!screen.contains("Nothing here") && !screen.contains("Reading the songs"), "{screen}");
}

#[test]
fn a_source_with_no_songs_says_so() {
    let _turn = turn();
    plugin("1", NONE);
    let mut app = app(true, false);
    if !found(&mut app) {
        return;
    }
    press(&mut app, KeyCode::Enter);
    let screen = until(&mut app, 20, "the answer", |s| s.contains("has no songs"));
    assert!(screen.contains("Late fixture has no songs on this record"), "{screen}");
}

#[test]
fn a_page_the_listener_left_is_not_disturbed_when_the_songs_come() {
    let _turn = turn();
    plugin("2", SONGS);
    let mut app = app(true, false);
    if !found(&mut app) {
        return;
    }
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Esc);
    let before = settle(&mut app, 100, 30);
    assert!(before.contains("Fixture Record"), "{before}");
    let end = Instant::now() + Duration::from_secs(4);
    while Instant::now() < end {
        settle(&mut app, 100, 30);
        std::thread::sleep(Duration::from_millis(50));
    }
    let after = settle(&mut app, 100, 30);
    assert_eq!(app.tabs.current().screen, chilpa_api::navigation::Screen::Search);
    assert!(!after.contains("Late Song"), "the songs came onto the page the listener went to\n{after}");
    assert!(after.contains("Fixture Record"), "{after}");
}
