//! Song Swarm from a copy of a record that Chilpa keeps behind the preferred one: two copies of one record and
//! three of another. Its own program, because the first test of a program decides what the library holds.

mod common;

use chiltuipa::app::{Item, Rows};
use common::{app, settle, turn_with};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

fn press(app: &mut chiltuipa::app::App, keys: &str) {
    for c in keys.chars() {
        let code = match c { '\n' => KeyCode::Enter, '\u{1b}' => KeyCode::Esc, c => KeyCode::Char(c) };
        app.key(KeyEvent::new(code, KeyModifiers::NONE));
    }
}

fn titles(app: &mut chiltuipa::app::App) -> Vec<String> {
    match &app.page().rows {
        Rows::Mixed(items) => items.iter().filter_map(|i| if let Item::Pick { row, .. } = i { Some(row.title.clone()) } else { None }).collect(),
        _ => Vec::new(),
    }
}

/// The search for `song` lists a row for each copy; a swarm started from each of them in turn starts with
/// the very copy chosen, holds the song once, and says nothing about a missing song.
fn swarm_from_each_copy(song: &str, copies: usize) {
    let mut app = app(true, false);
    press(&mut app, &format!(":search {song}\n"));
    let screen = settle(&mut app, 100, 24);
    let rows = screen.lines().filter(|l| l.contains(song) && l.contains("WAV")).count();
    assert_eq!(rows, copies, "one row for each copy\n{screen}");
    for at in 0..copies {
        press(&mut app, &format!(":search {song}\n"));
        settle(&mut app, 100, 24);
        press(&mut app, &"j".repeat(at));
        settle(&mut app, 100, 24);
        press(&mut app, ":swarm 6\n");
        let page = settle(&mut app, 100, 24);
        assert!(!page.contains("not in the library any more"), "copy {at}\n{page}");
        let list = titles(&mut app);
        assert!(list.len() > 3 && list[0] == song, "copy {at}: {list:?}\n{page}");
        assert_eq!(list.iter().filter(|t| *t == song).count(), 1, "copy {at}: the song twice in {list:?}");
        assert!(matches!(&app.page().rows, Rows::Mixed(items) if matches!(items.get(1), Some(Item::Pick { why, .. }) if why.contains("started from"))), "{page}");
        // Another list from the same copy.
        press(&mut app, "X");
        let again = settle(&mut app, 100, 24);
        assert!(!again.contains("not in the library any more"), "copy {at} again\n{again}");
        assert!(titles(&mut app).iter().filter(|t| *t == song).count() <= 1);
        press(&mut app, "\u{1b}");
    }
}

#[test]
fn a_swarm_from_a_hidden_copy_of_a_record_works_as_from_the_shown_one() {
    let _turn = turn_with(common::styles_in_copies);
    swarm_from_each_copy("Jazz song 3", 2);
}

#[test]
fn a_swarm_from_each_of_three_copies_of_a_record_works_too() {
    let _turn = turn_with(common::styles_in_copies);
    swarm_from_each_copy("Jazz song 1", 3);
}
