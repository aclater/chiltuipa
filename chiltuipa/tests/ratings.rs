//! Stars and hearts as a listener meets them: keys on a track row, on what
//! plays, and what the lists and the notice line say afterwards. The rating
//! is read back from Chilpa, and the music file is compared byte for byte.

mod common;

use chiltuipa::app::App;
use common::{app, settle, turn, wait};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

fn press(app: &mut App, keys: &str) {
    for c in keys.chars() {
        let code = match c { '\n' => KeyCode::Enter, '\u{1b}' => KeyCode::Esc, c => KeyCode::Char(c) };
        app.key(KeyEvent::new(code, KeyModifiers::NONE));
    }
}

fn screen(app: &mut App) -> String {
    settle(app, 80, 24)
}

/// The line of the screen with `word` in it.
fn line_of(screen: &str, word: &str) -> String {
    screen.lines().find(|line| line.contains(word)).unwrap_or_else(|| panic!("{word:?} is not on\n{screen}")).to_string()
}

/// The stars the library holds for the track with this title.
fn stars_of(app: &mut App, title: &str) -> i32 {
    let row = app.api.track_rows(&(1..=6).collect::<Vec<_>>()).into_iter().flatten().find(|row| row.title == title).expect("the track");
    app.api.marks().expect("marks").stars("track", row.id)
}

#[test]
fn a_number_key_rates_the_track_under_the_cursor_and_the_same_number_clears_it() {
    let turn = turn();
    let root = turn.clone();
    let file = root.join("music/Anna Bell/Morning Field/1 Dew.wav");
    let before = std::fs::read(&file).unwrap();
    let mut app = app(true, false);
    press(&mut app, "\n");
    let page = screen(&mut app);
    assert!(!line_of(&page, "Dew").contains('\u{2605}'), "{page}");

    press(&mut app, "*3");
    let rated = screen(&mut app);
    assert!(rated.contains("Dew: 3 stars"), "{rated}");
    assert!(line_of(&rated, " 1  Dew").contains("3\u{2605}"), "{rated}");
    assert!(!line_of(&rated, " 2  Gate").contains('\u{2605}'), "{rated}");
    assert_eq!(stars_of(&mut app, "Dew"), 3);

    press(&mut app, "*3");
    let cleared = screen(&mut app);
    assert!(cleared.contains("Dew: Unrated"), "{cleared}");
    assert!(!line_of(&cleared, " 1  Dew").contains('\u{2605}'), "{cleared}");
    assert_eq!(stars_of(&mut app, "Dew"), 0);

    press(&mut app, "j*1");
    assert!(screen(&mut app).contains("Gate: 1 star"), "one star is singular");
    press(&mut app, "*5");
    assert!(line_of(&screen(&mut app), " 2  Gate").contains("5\u{2605}"));
    press(&mut app, "*0");
    let zero = screen(&mut app);
    assert!(zero.contains("Gate: Unrated"), "{zero}");
    assert_eq!(stars_of(&mut app, "Gate"), 0);

    assert_eq!(std::fs::read(&file).unwrap(), before, "a rating is never written into the music file");
}

#[test]
fn a_rating_stays_for_the_next_start() {
    let _turn = turn();
    let mut first = app(true, false);
    press(&mut first, "\n");
    screen(&mut first);
    press(&mut first, "j*4");
    assert!(screen(&mut first).contains("Gate: 4 stars"));
    drop(first);
    let mut second = app(true, false);
    press(&mut second, "\n");
    assert!(line_of(&screen(&mut second), " 2  Gate").contains("4\u{2605}"));
}

#[test]
fn off_a_track_row_the_key_rates_what_plays_and_the_transport_says_so() {
    let _turn = turn();
    let mut app = app(true, false);
    // Nothing plays and the cursor is on a record: there is nothing to rate.
    press(&mut app, "*2");
    assert!(screen(&mut app).contains("Select a track to rate it"));
    press(&mut app, "\n");
    screen(&mut app);
    press(&mut app, "j\n");
    wait(&mut app, "the second track plays", |app| app.now.playing && app.now.title == "Gate");
    // Back to the list of records: the cursor is not on a track now.
    press(&mut app, "h");
    press(&mut app, "*2");
    let rated = screen(&mut app);
    assert!(rated.contains("Gate: 2 stars"), "{rated}");
    assert!(line_of(&rated, "volume").contains("2 stars"), "the transport line says it: {rated}");
    press(&mut app, "*2");
    let cleared = screen(&mut app);
    assert!(!line_of(&cleared, "volume").contains("star"), "{cleared}");
}

#[test]
fn the_heart_is_said_and_shown() {
    let _turn = turn();
    let mut app = app(true, false);
    press(&mut app, "\n");
    screen(&mut app);
    press(&mut app, "f");
    let liked = screen(&mut app);
    assert!(liked.contains("Dew: Favorite"), "{liked}");
    assert!(line_of(&liked, " 1  Dew").contains('\u{2665}'), "{liked}");
    press(&mut app, "f");
    let unliked = screen(&mut app);
    assert!(unliked.contains("Dew: Not a favorite"), "{unliked}");
    assert!(!line_of(&unliked, " 1  Dew").contains('\u{2665}'), "{unliked}");
    // Stars and heart together on one row, and the heart of what plays beside the transport.
    press(&mut app, "f*3\n");
    wait(&mut app, "it plays", |app| app.now.playing && app.now.title == "Dew");
    let both = screen(&mut app);
    let row = line_of(&both, " 1  Dew");
    assert!(row.contains("3\u{2605}") && row.contains('\u{2665}'), "{both}");
    assert!(line_of(&both, "volume").contains("3 stars \u{b7} Favorite"), "{both}");
}

#[test]
fn with_ratings_off_nothing_shows_and_the_key_says_why() {
    let _turn = turn();
    let mut app = app(true, false);
    press(&mut app, "\n");
    screen(&mut app);
    press(&mut app, "*3");
    assert!(line_of(&screen(&mut app), " 1  Dew").contains("3\u{2605}"));
    press(&mut app, ":set library.ratings false\n");
    let off = screen(&mut app);
    assert!(!line_of(&off, " 1  Dew").contains('\u{2605}'), "{off}");
    press(&mut app, "*4");
    assert!(screen(&mut app).contains("Ratings are turned off in the settings"));
    assert_eq!(stars_of(&mut app, "Dew"), 3, "turning them off keeps what was given, and the key changes nothing");
    press(&mut app, ":set library.ratings true\n");
    assert!(line_of(&screen(&mut app), " 1  Dew").contains("3\u{2605}"), "back as it was");
}

#[test]
fn the_keys_sheet_names_the_rating_keys_and_a_number_there_rates_nothing() {
    let _turn = turn();
    let mut app = app(true, false);
    press(&mut app, "\n?");
    let sheet = screen(&mut app);
    assert!(sheet.contains("Keyboard Shortcuts"), "{sheet}");
    app.key(KeyEvent::new(KeyCode::End, KeyModifiers::NONE));
    let end = screen(&mut app);
    assert!(end.contains("0-5") && end.contains("the same number again clears it"), "{end}");
    press(&mut app, "*3");
    press(&mut app, "\u{1b}");
    let after = screen(&mut app);
    assert!(!line_of(&after, " 1  Dew").contains('\u{2605}'), "{after}");
    assert_eq!(stars_of(&mut app, "Dew"), 0);
}

#[test]
fn where_the_keymap_leaves_the_digits_free_a_lone_digit_rates() {
    let _turn = turn();
    let mut app = app(true, false);
    app.api.keys_command("keymap", "letters");
    press(&mut app, "\n");
    screen(&mut app);
    press(&mut app, "4");
    let rated = screen(&mut app);
    assert!(rated.contains("Dew: 4 stars"), "{rated}");
    app.api.keys_command("keymap", "vi");
}

#[test]
fn the_star_key_waits_for_a_number_and_any_other_key_drops_it() {
    let _turn = turn();
    let mut app = app(true, false);
    press(&mut app, "\n");
    screen(&mut app);
    press(&mut app, "*");
    assert!(screen(&mut app).contains("Stars: press 0 to 5"));
    // Escape only drops the wait: it does not go back a page.
    press(&mut app, "\u{1b}");
    let dropped = screen(&mut app);
    assert!(!dropped.contains("Stars: press 0 to 5") && dropped.contains(" 1  Dew"), "{dropped}");
    // A key that is not a number goes on its way, and the wait is over.
    press(&mut app, "*j3");
    let after = screen(&mut app);
    assert!(!after.contains("stars") && !after.contains("Stars: press"), "{after}");
    assert_eq!(stars_of(&mut app, "Dew"), 0);
    assert_eq!(stars_of(&mut app, "Gate"), 0);
}
