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
 search) member='"result":{{"albums":[{{"kind":"album","ref":"album:late","title":"Fixture Record","artist":"Fixture Band"}}],"playlists":[{{"kind":"playlist","ref":"playlist:late","title":"Fixture List"}}]}}' ;;
 album.get|playlist.get) sleep {delay}; member='{answer}' ;;
 *) member='"result":{{}}' ;;
 esac
 printf '{{"jsonrpc":"2.0","id":%s,%s}}\n' "$id" "$member"
done
"##);
    std::fs::write(folder.join("plugin"), script).unwrap();
    std::fs::set_permissions(folder.join("plugin"), std::fs::Permissions::from_mode(0o755)).unwrap();
}

const SONGS: &str = r#""result":{"album":{"kind":"album","ref":"album:late","title":"Fixture Record","artist":"Fixture Band"},"playlist":{"kind":"playlist","ref":"playlist:late","title":"Fixture List"},"tracks":[{"kind":"track","ref":"track:one","title":"Late Song","artist":"Fixture Band","album":"Fixture Record","duration_ms":30000},{"kind":"track","ref":"track:two","title":"Later Song","artist":"Fixture Band","album":"Fixture Record","duration_ms":30000}]}"#;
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
fn found(app: &mut App, title: &str) -> bool {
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
    until(app, 15, "the record in the search", |s| s.contains(title));
    press(app, KeyCode::Home);
    for _ in 0..40 {
        let at = app.page().cursor;
        if matches!(app.item(at), Some(Item::Source { title: here, .. }) if here == title) {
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
    if !found(&mut app, "Fixture Record") {
        return;
    }
    press(&mut app, key);
    assert_eq!(app.tabs.current().screen, chilpa_api::navigation::Screen::Album);
    let screen = settle(&mut app, 100, 30);
    assert!(screen.contains("Reading it from Late fixture"), "the page does not say that it waits\n{screen}");
    assert!(!screen.contains("Nothing here"), "{screen}");
    // The songs come by themselves, with the cursor on the first.
    let screen = until(&mut app, 20, "the songs", |s| s.contains("Late Song"));
    assert!(screen.contains("Later Song") && !screen.contains("Reading it from"), "{screen}");
    let at = app.page().cursor;
    assert!(matches!(app.item(at), Some(Item::Track { row, .. }) if row.title == "Late Song"), "the cursor is not on the first song");
    // The page does not stamp the record as the origin of queues started later.
    assert!(app.api.browse_origin().is_none(), "the record became the origin of later queues");
}

#[test]
fn a_source_that_fails_is_named_in_words_and_the_page_is_not_empty() {
    let _turn = turn();
    plugin("1", FAILS);
    let mut app = app(true, false);
    if !found(&mut app, "Fixture Record") {
        return;
    }
    press(&mut app, KeyCode::Enter);
    let screen = until(&mut app, 20, "the failure", |s| s.contains("Late fixture: "));
    assert!(screen.contains("Late fixture: "), "{screen}");
    assert!(!screen.contains("Nothing here") && !screen.contains("Reading it from"), "{screen}");
}

#[test]
fn a_source_with_no_songs_says_so() {
    let _turn = turn();
    plugin("1", NONE);
    let mut app = app(true, false);
    if !found(&mut app, "Fixture Record") {
        return;
    }
    press(&mut app, KeyCode::Enter);
    let screen = until(&mut app, 20, "the answer", |s| s.contains("No songs in it"));
    assert!(screen.contains("Late fixture: No songs in it: it is empty"), "{screen}");
}

#[test]
fn a_page_the_listener_left_is_not_disturbed_when_the_songs_come() {
    let _turn = turn();
    plugin("2", SONGS);
    let mut app = app(true, false);
    if !found(&mut app, "Fixture Record") {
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

#[test]
fn a_playlist_of_a_source_waits_and_then_shows_its_songs_and_says_so_to_a_screen_reader() {
    let _turn = turn();
    plugin("2", SONGS);
    let mut app = app(true, false);
    app.reader.on = true;
    if !found(&mut app, "Fixture List") {
        return;
    }
    press(&mut app, KeyCode::Enter);
    let screen = settle(&mut app, 100, 30);
    assert!(screen.contains("Reading it from Late fixture"), "{screen}");
    let screen = until(&mut app, 20, "the songs", |s| s.contains("Late Song"));
    assert!(screen.contains("Later Song"), "{screen}");
    assert_eq!(app.notice, "2 songs", "the arrival is not said");
    let at = app.page().cursor;
    assert!(matches!(app.item(at), Some(Item::Track { row, .. }) if row.title == "Late Song"), "the cursor is not on the first song");
}

#[test]
fn a_source_that_does_not_answer_in_time_ends_in_words_not_in_waiting() {
    let _turn = turn();
    // The source answers after 8 seconds; the page gives up after 2 (Chilpa itself waits 30, and does not
    // ask at all a source that is off or not readable, which no answer would ever end).
    plugin("8", SONGS);
    let mut app = app(true, false);
    if !found(&mut app, "Fixture Record") {
        return;
    }
    app.source_patience = Duration::from_secs(2);
    press(&mut app, KeyCode::Enter);
    let screen = settle(&mut app, 100, 30);
    assert!(screen.contains("Reading it from Late fixture"), "{screen}");
    let screen = until(&mut app, 6, "the end of the wait", |s| !s.contains("Reading it from"));
    assert!(screen.contains("Late fixture: It does not answer now; try again when it is back"), "{screen}");
}

fn png(path: &std::path::Path, shade: u8) {
    image::RgbImage::from_pixel(8, 8, image::Rgb([shade, 40, 90])).save(path).unwrap();
}

/// A picture of a source that arrives after the page was opened is drawn without a key (#249): the window
/// reports a change, the cover of the page is the new one, and pictures that keep arriving are drawn at most
/// four times a second. Chilpa serves pictures over https only, so the revision is raised by the way a
/// listener chooses a cover for the record, which moves the pictures' revision as an arriving one does.
#[test]
fn a_picture_that_arrives_late_is_drawn_again_without_a_key() {
    let _turn = turn();
    plugin("1", SONGS);
    let mut app = app(true, false);
    if !found(&mut app, "Fixture Record") {
        return;
    }
    press(&mut app, KeyCode::Enter);
    until(&mut app, 20, "the songs", |s| s.contains("Late Song"));
    // Whatever moved so far is taken in, then nothing moves.
    std::thread::sleep(Duration::from_millis(300));
    app.pictures_tick();
    std::thread::sleep(Duration::from_millis(300));
    assert!(!app.pictures_tick(), "nothing arrived, yet the window says it changed");
    let (before, _, _) = app.beside();
    let id = app.tabs.current().id;
    assert!(id < 0, "the page is not a record of a source");
    let dir = std::env::temp_dir().join(format!("chiltuipa-late-cover-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (first, second) = (dir.join("first.png"), dir.join("second.png"));
    png(&first, 200);
    png(&second, 20);
    assert!(app.api.choose_album_art(id, Some(&first)));
    assert!(app.pictures_tick(), "a picture arrived and the window was not told to draw");
    let (after, _, _) = app.beside();
    assert!(!after.is_empty() && after != before, "the cover of the page is not the new one: {before:?} -> {after:?}");
    // Another one right behind it waits for the next quarter of a second, and is then drawn.
    assert!(app.api.choose_album_art(id, Some(&second)));
    assert!(!app.pictures_tick(), "drawn again within a quarter of a second");
    std::thread::sleep(Duration::from_millis(300));
    assert!(app.pictures_tick(), "the held back picture was never drawn");
    assert!(!app.pictures_tick());
    // Nothing keeps the fast tick on.
    assert!(!app.busy());
    let _ = std::fs::remove_dir_all(&dir);
}
