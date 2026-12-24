//! The screen reader mode (#99, #100, #102, #103): what stands on the screen for a screen reader after a key.
//! What Orca then speaks is the bench's part (`tests/screen_reader`).

mod common;

use chiltuipa::app::App;
use chiltuipa::reader::{Reader, Wanted};
use common::{app, settle, turn};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::backend::TestBackend;

fn press(app: &mut App, key: KeyCode) {
    app.key(KeyEvent::new(key, KeyModifiers::NONE));
}

fn command(app: &mut App, text: &str) {
    press(app, KeyCode::Char(':'));
    text.chars().for_each(|c| press(app, KeyCode::Char(c)));
    press(app, KeyCode::Enter);
}

/// The albums tab in the screen reader mode, everything read.
fn reading() -> App {
    let mut app = app(true, true);
    app.reader = Reader::new(Wanted::On);
    app.gallery.renew(chiltuipa::art::Kind::Off);
    command(&mut app, "go library");
    settle(&mut app, 100, 30);
    press(&mut app, KeyCode::Home);
    settle(&mut app, 100, 30);
    app
}

/// The screen, the lines a sentence stands in, and the line the cursor is on.
fn look(app: &mut App) -> (String, [String; 2], String) {
    settle(app, 100, 30);
    let mut screen = ratatui::Terminal::new(TestBackend::new(100, 30)).unwrap();
    screen.draw(|frame| chiltuipa::ui::draw(frame, app)).unwrap();
    let text = common::text(screen.backend());
    let line = |y: u16| text.lines().nth(usize::from(y)).unwrap_or_default().trim().to_string();
    let place = app.reader.place;
    let cursor = line(screen.backend().cursor_position().y);
    (text.clone(), [line(place.y), line(place.y + place.height - 1)], cursor)
}

fn said(places: &[String; 2]) -> &str {
    places.iter().find(|line| !line.is_empty()).map_or("", String::as_str)
}

#[test]
fn a_letter_key_says_the_row_whole_each_time() {
    let _turn = turn();
    let mut app = reading();
    let mut before = None;
    for want in ["Stones", "Morning Field", "Stones", "Morning Field"] {
        press(&mut app, KeyCode::Char(if want == "Stones" { 'j' } else { 'k' }));
        let (_, places, cursor) = look(&mut app);
        assert!(said(&places).starts_with(want), "{places:?}");
        assert!(cursor.starts_with(want), "the cursor is on the row: {cursor}");
        assert_ne!(Some(&places), before.as_ref(), "the same cells twice would tell nothing");
        before = Some(places);
    }
}

#[test]
fn an_arrow_key_moves_the_cursor_and_says_nothing_beside_it() {
    let _turn = turn();
    let mut app = reading();
    press(&mut app, KeyCode::Down);
    let (_, places, cursor) = look(&mut app);
    assert_eq!(said(&places), "", "the reader speaks the line of the cursor by itself");
    assert!(cursor.starts_with("Stones"), "{cursor}");
}

#[test]
fn the_end_of_a_list_is_said_every_time_and_the_cursor_goes_to_the_sentence() {
    let _turn = turn();
    let mut app = reading();
    press(&mut app, KeyCode::End);
    look(&mut app);
    for key in [KeyCode::Down, KeyCode::Down, KeyCode::Char('j')] {
        press(&mut app, key);
        let (_, places, cursor) = look(&mut app);
        assert_eq!(said(&places), "End of list", "{key:?}");
        assert_eq!(cursor == "End of list", key == KeyCode::Down, "{key:?}: {cursor}");
    }
    press(&mut app, KeyCode::Home);
    look(&mut app);
    press(&mut app, KeyCode::Char('k'));
    assert_eq!(said(&look(&mut app).1), "Start of list");
}

#[test]
fn no_page_shows_a_drawing_character() {
    let _turn = turn();
    let mut app = reading();
    for page in ["playlists", "go library", "go home", "go settings", "outputs", "plugins", "lyrics", "help"] {
        command(&mut app, page);
        let (screen, _, _) = look(&mut app);
        let drawn: Vec<char> = screen.chars().filter(|c| matches!(c, '\u{2190}'..='\u{21ff}' | '\u{2500}'..='\u{25ff}' | '\u{2800}'..='\u{28ff}' | '♥' | '★')).collect();
        assert!(drawn.is_empty(), "{page}: {drawn:?}\n{screen}");
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Esc);
    }
}

#[test]
fn an_error_is_said_whole_and_a_tick_does_not_say_it_again() {
    let _turn = turn();
    let mut app = reading();
    command(&mut app, "theme pink");
    press(&mut app, KeyCode::Esc);
    look(&mut app);
    command(&mut app, "start albums");
    let first = look(&mut app).1;
    assert!(said(&first).contains("albums page next time"), "{first:?}");
    assert_eq!(look(&mut app).1, first, "nothing moves without a key");
    command(&mut app, "start home");
}

#[test]
fn the_wish_is_read_and_auto_starts_off() {
    for (name, want) in [("auto", Some(Wanted::Auto)), ("on", Some(Wanted::On)), (" off", Some(Wanted::Off)), ("yes", None)] {
        assert_eq!(Wanted::named(name), want);
    }
    assert!(Reader::new(Wanted::On).on);
    assert!(!Reader::new(Wanted::Auto).on && !Reader::new(Wanted::Off).on, "the start does not wait for the desktop");
}

#[test]
fn a_clock_that_moved_on_does_not_hide_the_end_of_a_list() {
    let _turn = turn();
    let mut app = reading();
    press(&mut app, KeyCode::End);
    look(&mut app);
    // The time shown is taken at the key, so with music playing the player's lines differ after each one.
    app.now = chiltuipa::app::Playing { path: "/x.wav".into(), title: "Dew".into(), playing: true, seconds: 5.0, total: 30.0, ..Default::default() };
    let mut screen = ratatui::Terminal::new(TestBackend::new(100, 30)).unwrap();
    screen.draw(|frame| chiltuipa::ui::draw(frame, &mut app)).unwrap();
    app.now.seconds = 9.0;
    press(&mut app, KeyCode::Char('j'));
    screen.draw(|frame| chiltuipa::ui::draw(frame, &mut app)).unwrap();
    let text = common::text(screen.backend());
    assert!(text.contains("0:09 / 0:30") && text.contains("End of list"), "{text}");
}

#[test]
fn a_start_is_said_with_the_title_even_when_it_comes_a_moment_later() {
    let _turn = turn();
    let mut app = reading();
    look(&mut app);
    let mut screen = ratatui::Terminal::new(TestBackend::new(100, 30)).unwrap();
    let mut shown = |app: &mut App| {
        screen.draw(|frame| chiltuipa::ui::draw(frame, app)).unwrap();
        let text = common::text(screen.backend());
        text.lines().skip(usize::from(app.reader.place.y)).map(str::trim).collect::<String>()
    };
    press(&mut app, KeyCode::Enter);
    app.now = chiltuipa::app::Playing { path: "/x.wav".into(), playing: true, ..Default::default() };
    assert!(!shown(&mut app).contains("Playing"));
    app.now.title = "Dew".into();
    assert!(shown(&mut app).contains("Playing: Dew"));
}

#[test]
fn an_error_that_stops_a_second_try_is_said_again() {
    let _turn = turn();
    let mut app = reading();
    look(&mut app);
    let mut screen = ratatui::Terminal::new(TestBackend::new(100, 30)).unwrap();
    let mut shown = |app: &mut App| {
        screen.draw(|frame| chiltuipa::ui::draw(frame, app)).unwrap();
        let text = common::text(screen.backend());
        text.lines().skip(usize::from(app.reader.place.y)).map(str::trim).collect::<String>()
    };
    let stopped = chiltuipa::app::Playing { path: "/x.wav".into(), error: "the device is gone".into(), ..Default::default() };
    app.now = stopped.clone();
    assert!(shown(&mut app).contains("the device is gone"));
    for _ in 0..2 {
        press(&mut app, KeyCode::Enter);
        app.now = chiltuipa::app::Playing { playing: true, ..stopped.clone() };
        shown(&mut app);
        app.now = stopped.clone();
        let said = shown(&mut app);
        assert_eq!(said.matches("the device is gone").count(), 1, "{said}");
    }
}
