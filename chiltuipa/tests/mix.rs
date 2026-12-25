//! Song Swarm as the listener meets it: `R` and `:swarm` on a song, a record, an artist or a playlist,
//! another list, saving it as a playlist, the mouse, the screen reader mode, and what is said when there
//! is no song. On ratatui's test backend over a real facade and a
//! library of made-up music in four styles.

mod common;

use chiltuipa::app::{App, Item, Rows};
use common::{app, settle, turn_with, wait};
use chiltuipa::reader::{Reader, Wanted};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::backend::TestBackend;

fn press(app: &mut App, keys: &str) {
    for c in keys.chars() {
        let code = match c { '\n' => KeyCode::Enter, '\u{1b}' => KeyCode::Esc, c => KeyCode::Char(c) };
        app.key(KeyEvent::new(code, KeyModifiers::NONE));
    }
}

fn shows(screen: &str, words: &[&str]) {
    for word in words {
        assert!(screen.contains(word), "{word:?} is not on\n{screen}");
    }
}

/// The titles of the songs of the open mix, in order.
fn titles(app: &mut App) -> Vec<String> {
    match &app.page().rows {
        Rows::Mixed(items) => items.iter().filter_map(|i| if let Item::Pick { row, .. } = i { Some(row.title.clone()) } else { None }).collect(),
        _ => Vec::new(),
    }
}

/// The titles of the open playlist, in order.
fn playlist_titles(app: &mut App) -> Vec<String> {
    match &app.page().rows {
        Rows::Mixed(items) => items.iter().filter_map(|i| if let Item::Track { row, .. } = i { Some(row.title.clone()) } else { None }).collect(),
        _ => Vec::new(),
    }
}

/// The terminal cursor after one frame, and the screen.
fn cursor(app: &mut App) -> ((u16, u16), String) {
    let mut screen = ratatui::Terminal::new(TestBackend::new(100, 24)).unwrap();
    screen.draw(|frame| chiltuipa::ui::draw(frame, app)).unwrap();
    let at = screen.get_cursor_position().unwrap();
    ((at.x, at.y), common::text(screen.backend()))
}

/// Finds the first jazz song (the cursor lands on it) and starts a mix of `len` songs from it.
fn start(app: &mut App, len: usize) -> String {
    press(app, ":search Jazz song 1\n");
    settle(app, 100, 24);
    press(app, &format!(":swarm {len}\n"));
    settle(app, 100, 24)
}

#[test]
fn a_mix_from_a_song_lists_it_first_with_title_artist_and_reason() {
    let _turn = turn_with(common::styles);
    let mut app = app(true, false);
    press(&mut app, ":search Jazz song 1\n");
    settle(&mut app, 100, 24);
    press(&mut app, "R");
    let page = settle(&mut app, 100, 24);
    shows(&page, &["Song Swarm", "Songs that fit Jazz song 1 · 8 songs", "The song you started from", "Same genre (Jazz"]);
    // The genre carried an escape sequence; none of it reaches the screen.
    assert!(!page.contains('\u{1b}'), "an escape is on\n{page}");
    // The first song is the one the mix started from, and the others are from its style.
    let list = titles(&mut app);
    assert!(list.len() > 4 && list[0].starts_with("Jazz"), "{list:?}");
    assert!(list.iter().all(|t| t.starts_with("Jazz")), "{list:?}");
    // The cursor is on the selected row, which reads title, artist, reason.
    let ((x, y), screen) = cursor(&mut app);
    let line: &str = screen.lines().nth(usize::from(y)).unwrap();
    shows(line, &[&list[0], "·", "The song you started from"]);
    assert!(x > 0);
    // Enter plays from that row, the list as the queue.
    press(&mut app, "j\n");
    wait(&mut app, "the mix plays", |app| app.now.playing && app.now.title.starts_with("Jazz"));
    assert_eq!(app.now.count, list.len());
}

#[test]
fn again_gives_other_songs_and_a_mix_can_be_saved_in_order() {
    let _turn = turn_with(common::styles);
    let mut app = app(true, false);
    start(&mut app, 5);
    let first = titles(&mut app);
    assert_eq!(first.len(), 5, "{first:?}");
    press(&mut app, "X");
    let page = settle(&mut app, 100, 24);
    shows(&page, &["Songs that fit", "Another list from the same song"]);
    let second = titles(&mut app);
    assert!(!second.is_empty() && second.iter().all(|t| !first[1..].contains(t) || t == &first[0]), "{first:?} then {second:?}");
    // The command does the same.
    press(&mut app, ":mix again\n");
    settle(&mut app, 100, 24);
    assert!(!titles(&mut app).is_empty());

    // Save: the picker has the name "Like ..." typed; Enter makes it, in the list's order.
    let shown = titles(&mut app);
    press(&mut app, "W");
    let picker = settle(&mut app, 100, 24);
    shows(&picker, &["Make a playlist named Like Jazz song"]);
    press(&mut app, "\n");
    shows(&settle(&mut app, 100, 24), &["Added 5 tracks to Like Jazz song"]);
    press(&mut app, ":playlists\n");
    settle(&mut app, 100, 24);
    press(&mut app, "\n");
    shows(&settle(&mut app, 100, 24), &["Like Jazz song"]);
    assert_eq!(playlist_titles(&mut app), shown);
}

#[test]
fn no_song_to_start_from_is_said_in_words() {
    let _turn = turn_with(common::styles);
    let mut app = app(true, false);
    // On the page of an unknown word, nothing plays and nothing is under the cursor.
    press(&mut app, ":search nothing has this name\n");
    settle(&mut app, 100, 24);
    press(&mut app, "R");
    shows(&settle(&mut app, 100, 24), &["Put the cursor on a song, a record, an artist or a playlist"]);
    press(&mut app, ":swarm\n");
    shows(&settle(&mut app, 100, 24), &["Put the cursor on a song, a record, an artist or a playlist"]);
    press(&mut app, "\u{1b}");
    press(&mut app, ":mix 500\n");
    shows(&settle(&mut app, 100, 24), &["A Song Swarm has 1 to 100 songs"]);
    press(&mut app, "\u{1b}");
    press(&mut app, ":swarm again\n");
    shows(&settle(&mut app, 100, 24), &["Open a Song Swarm first"]);
    press(&mut app, "\u{1b}");
    // Keys that belong to a mix do nothing elsewhere.
    press(&mut app, "XW");
    assert!(app.picker.is_none());
}

#[test]
fn nothing_redraws_while_the_mix_is_idle() {
    let _turn = turn_with(common::styles);
    let mut app = app(true, false);
    start(&mut app, 25);
    for _ in 0..5 {
        assert!(!app.tick(), "a tick says something changed with nothing going on");
        assert!(!app.busy());
    }
}

/// The tab `:go NAME` leads to, its rows read.
fn go(app: &mut App, name: &str) {
    press(app, &format!(":go {name}\n"));
    settle(app, 100, 24);
}

#[test]
fn a_record_an_artist_and_a_playlist_start_one_from_their_first_song() {
    let _turn = turn_with(common::styles);
    let mut app = app(true, false);
    start(&mut app, 5);
    let list = titles(&mut app);
    press(&mut app, ":swarm save\n");
    settle(&mut app, 100, 24);
    press(&mut app, "\n");
    settle(&mut app, 100, 24);
    press(&mut app, ":playlists\n");
    settle(&mut app, 100, 24);
    press(&mut app, "R");
    let page = settle(&mut app, 100, 24);
    shows(&page, &[&format!("Songs that fit {}", list[0])]);
    for place in ["albums", "artists"] {
        go(&mut app, place);
        press(&mut app, "g");
        settle(&mut app, 100, 24);
        let under = app.beside();
        press(&mut app, "R");
        settle(&mut app, 100, 24);
        let Rows::Mixed(items) = &app.page().rows else { panic!("no list from {place}") };
        let Some(Item::Pick { row, .. }) = items.iter().find(|i| matches!(i, Item::Pick { .. })) else { panic!("no song from {place}") };
        // The first song of what was under the cursor: its record, or the artist itself.
        assert!([&row.album, &row.artist].contains(&&under.1), "{place}: {under:?} gave {} of {}", row.title, row.artist);
    }
}

#[test]
fn the_everyday_keys_work_on_its_rows() {
    let _turn = turn_with(common::styles);
    let mut app = app(true, false);
    start(&mut app, 5);
    press(&mut app, "j");
    settle(&mut app, 100, 24);
    // The menu of the song, a rating, the choice of a playlist, and back.
    press(&mut app, "o");
    assert!(app.menu.is_some(), "a song of the list has a menu");
    press(&mut app, "\u{1b}");
    press(&mut app, "P");
    shows(&settle(&mut app, 100, 24), &["Add 1 track to a playlist"]);
    press(&mut app, "\u{1b}");
    press(&mut app, "*4");
    shows(&settle(&mut app, 100, 24), &["4"]);
    let title = titles(&mut app)[1].clone();
    let page = settle(&mut app, 100, 24);
    let line = page.lines().find(|l| l.contains(&title)).unwrap();
    assert!(line.contains('★'), "the stars stand on the row: {line:?}");
    // A sheet or a page over it takes the keys: no other list is made under it.
    let before = titles(&mut app);
    press(&mut app, "?X\u{1b}");
    settle(&mut app, 100, 24);
    press(&mut app, ":settings\nX\u{1b}");
    settle(&mut app, 100, 24);
    assert_eq!(titles(&mut app), before);
    // Going back shows where it was started from.
    press(&mut app, "\u{1b}");
    app.key(KeyEvent::new(KeyCode::Left, KeyModifiers::NONE));
    assert!(!settle(&mut app, 100, 24).contains("Songs that fit"));
}

#[test]
fn a_click_selects_a_song_of_the_list_and_a_second_one_plays_from_it() {
    let _turn = turn_with(common::styles);
    let mut app = app(true, false);
    start(&mut app, 5);
    let screen = settle(&mut app, 100, 24);
    let list = titles(&mut app);
    let y = screen.lines().position(|l| l.contains(&format!("{}  ", list[2]))).unwrap() as u16;
    let click = |app: &mut App| app.mouse(MouseEvent { kind: MouseEventKind::Down(MouseButton::Left), column: 10, row: y, modifiers: KeyModifiers::NONE });
    assert!(click(&mut app));
    assert!(matches!({ let at = app.page().cursor; app.item(at) }, Some(Item::Pick { row, .. }) if row.title == list[2]));
    settle(&mut app, 100, 24);
    assert!(click(&mut app));
    wait(&mut app, "the second click plays", |app| app.now.playing && !app.now.title.is_empty());
    assert_eq!((app.now.title.clone(), app.now.count), (list[2].clone(), 5));
}

#[test]
fn the_screen_reader_mode_says_the_row_with_its_reason_and_the_name_of_the_page() {
    let _turn = turn_with(common::styles);
    let mut app = app(true, false);
    app.reader = Reader::new(Wanted::On);
    app.gallery.renew(chiltuipa::art::Kind::Off);
    let said = |app: &mut App| {
        let page = settle(app, 100, 30);
        let place = app.reader.place;
        page.lines().skip(usize::from(place.y)).take(usize::from(place.height)).map(str::trim).collect::<Vec<_>>().join(" ")
    };
    press(&mut app, ":search Jazz song 1\n");
    settle(&mut app, 100, 30);
    press(&mut app, "R");
    let page = said(&mut app);
    shows(&page, &["Song Swarm"]);
    let list = titles(&mut app);
    press(&mut app, "j");
    shows(&said(&mut app), &[&list[1], "Same genre (Jazz"]);
    press(&mut app, "X");
    shows(&said(&mut app), &["Another list from the same song"]);
}

fn queue(app: &App) -> usize {
    app.api.queue_paths().len()
}

/// Ticks until `done`, for at most ten seconds; says what it waited for.
fn until(app: &mut App, what: &str, done: impl Fn(&App) -> bool) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !done(app) {
        assert!(std::time::Instant::now() < end, "not within 10 s: {what}; the line says {:?}", app.notice);
        app.tick();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[test]
fn without_end_it_adds_songs_while_few_are_left_and_stops_with_the_same_key() {
    let _turn = turn_with(common::styles);
    let mut app = app(true, false);
    start(&mut app, 3);
    let first = titles(&mut app);
    press(&mut app, "E");
    shows(&settle(&mut app, 100, 24), &["goes on without end"]);
    assert!(app.mix_is_on());
    until(&mut app, "more songs than the list has", |app| queue(app) > first.len());
    assert!(app.now.playing && app.now.title == first[0], "it plays from the start of the list: {}", app.now.title);
    // 40 songs on, more than the library has: it never runs out, and the queue stays short.
    for n in 0..40 {
        let index = app.now.index;
        app.api.next_track();
        until(&mut app, &format!("song {n} after the first"), |app| app.now.index != index && app.now.playing);
        until(&mut app, &format!("songs after song {n}"), |app| app.api.queue_order().len() > 5);
        assert!(app.api.queue_order().len() < 40, "{} songs wait", app.api.queue_order().len());
    }
    assert!(!app.notice.contains("Added"), "songs come quietly: {:?}", app.notice);
    // Off: nothing more is added, and what plays goes on.
    press(&mut app, "E");
    shows(&settle(&mut app, 100, 24), &["no more songs are added"]);
    let long = queue(&app);
    for _ in 0..3 {
        let index = app.now.index;
        app.api.next_track();
        until(&mut app, "the next song", |app| app.now.index != index);
    }
    assert_eq!((queue(&app), app.now.playing), (long, true));
    // Off once more is refused, and forgets nothing.
    press(&mut app, ":swarm off\n");
    assert_eq!(app.command.as_ref().map(|line| line.error.as_str()), Some("No Song Swarm goes on by itself now"));
    press(&mut app, "\u{1b}");
    // And on again, in the same queue, which holds more than the list by now.
    let title = app.now.title.clone();
    press(&mut app, "E");
    shows(&settle(&mut app, 100, 24), &["goes on without end"]);
    assert_eq!(app.now.title, title, "what plays was left alone");
    for _ in 0..30 {
        if queue(&app) > long { break }
        let index = app.now.index;
        app.api.next_track();
        until(&mut app, "the next song", |app| app.now.index != index && app.now.playing);
        until(&mut app, "ten songs left, or more", |app| app.api.queue_order().len() > 10);
    }
    assert!(queue(&app) > long, "nothing came after it was switched on again");
    press(&mut app, ":swarm on\n");
    shows(&settle(&mut app, 100, 24), &["goes on without end already"]);
    press(&mut app, "\u{1b}");
}

#[test]
fn without_end_it_ends_by_itself_when_something_else_is_played() {
    let _turn = turn_with(common::styles);
    let mut app = app(true, false);
    press(&mut app, ":swarm off\n");
    shows(&settle(&mut app, 100, 24), &["No Song Swarm goes on"]);
    press(&mut app, "\u{1b}");
    start(&mut app, 3);
    press(&mut app, ":swarm on\n");
    until(&mut app, "more songs", |app| queue(app) > 3);
    // E on another list leaves the queue alone, and says what to do.
    press(&mut app, ":swarm off\n");
    press(&mut app, "X");
    settle(&mut app, 100, 24);
    let before = queue(&app);
    press(&mut app, "E");
    shows(&settle(&mut app, 100, 24), &["Something else plays"]);
    assert_eq!((queue(&app), app.mix_is_on()), (before, false));
    press(&mut app, "\n");
    settle(&mut app, 100, 24);
    press(&mut app, "E");
    until(&mut app, "more songs", |app| app.mix_is_on() && queue(app) > 3);
    // A record takes the place of the queue.
    go(&mut app, "albums");
    press(&mut app, "g");
    let paths = app.api.queue_paths().to_vec();
    app.api.play_from(&paths[..1], 0);
    until(&mut app, "its end", |app| !app.mix_is_on());
    assert!(app.notice.contains("another queue plays now"), "{:?}", app.notice);
    settle(&mut app, 100, 24);
    assert_eq!(queue(&app), 1, "nothing was added to the other queue");
}

#[test]
fn without_end_it_never_starts_the_music_by_itself() {
    let _turn = turn_with(common::styles);
    let mut app = app(true, false);
    start(&mut app, 3);
    press(&mut app, "E");
    until(&mut app, "more songs", |app| queue(app) > 3);
    app.api.clear_queue();
    for _ in 0..100 {
        app.tick();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(!app.now.playing && queue(&app) == 0 && !app.mix_is_on());
}

#[test]
fn on_the_queue_page_it_starts_from_the_song_under_the_cursor() {
    let _turn = turn_with(common::styles);
    let mut app = app(true, false);
    start(&mut app, 4);
    let list = titles(&mut app);
    press(&mut app, "\n");
    wait(&mut app, "the list plays", |app| app.now.playing && !app.now.title.is_empty());
    press(&mut app, "q");
    settle(&mut app, 100, 24);
    press(&mut app, "g");
    let mut steps = 0;
    while !matches!({ let at = app.page().cursor; app.item(at) }, Some(Item::Track { row, .. }) if row.title == list[2]) {
        press(&mut app, "j");
        steps += 1;
        assert!(steps < 12, "{} is not on the queue page", list[2]);
    }
    press(&mut app, "R");
    shows(&settle(&mut app, 100, 24), &[&format!("Songs that fit {}", list[2])]);
}
