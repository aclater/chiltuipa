//! A compilation a server tore into one album for each artist is one album in
//! the list, on its page and in a search. Each test starts from the list, as a
//! listener does, and not from the id of a part.

mod common;

use chiltuipa::app::Item;
use common::{app, settle, torn_compilation, turn_with, wait};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

fn key(app: &mut chiltuipa::app::App, code: KeyCode) {
    app.key(KeyEvent::new(code, KeyModifiers::NONE));
}

fn open_entry(app: &mut chiltuipa::app::App, title: &str) {
    key(app, KeyCode::Home);
    for _ in 0..12 {
        let at = app.page().cursor;
        if matches!(app.item(at), Some(Item::Album(a)) if a.title == title) {
            break;
        }
        key(app, KeyCode::Down);
    }
}

#[test]
fn the_list_shows_one_album_and_its_page_lists_every_song_in_order() {
    let _turn = turn_with(torn_compilation);
    let mut app = app(true, false);
    let list = settle(&mut app, 110, 30);
    assert_eq!(list.matches("Now Music").count(), 1, "one entry\n{list}");
    assert!(list.contains("Various Artists"), "{list}");
    // The records of one name by one artist are joined as they were before, and not with the compilation.
    assert!(list.lines().filter(|l| l.contains("Greatest Hits") || l.contains("Live")).all(|l| l.contains("Band") && !l.contains("Various")), "{list}");
    open_entry(&mut app, "Now Music");
    key(&mut app, KeyCode::Enter);
    let page = settle(&mut app, 110, 30);
    let at: Vec<usize> = (1..=4).filter_map(|n| page.find(&format!("Song {n}"))).collect();
    assert_eq!(at.len(), 4, "every song is a line\n{page}");
    assert!(at.windows(2).all(|w| w[0] < w[1]), "in the order of the record\n{page}");
    assert!(!page.contains("songs ·"), "no line for an edition\n{page}");
    // Enter on the first song plays it.
    key(&mut app, KeyCode::Enter);
    wait(&mut app, "the first song plays", |app| app.now.title == "Song 1" && app.now.playing);
    app.api.stop();
}

#[test]
fn queue_and_play_all_on_the_joined_entry_take_all_songs_in_order() {
    let _turn = turn_with(torn_compilation);
    let mut app = app(true, false);
    settle(&mut app, 110, 30);
    open_entry(&mut app, "Now Music");
    app.run("list.queue", &serde_json::Value::Null);
    key(&mut app, KeyCode::Char('q'));
    let queue = settle(&mut app, 110, 30);
    let at: Vec<usize> = (1..=4).filter_map(|n| queue.find(&format!("Song {n}"))).collect();
    assert_eq!(at.len(), 4, "all songs are queued\n{queue}");
    assert!(at.windows(2).all(|w| w[0] < w[1]), "in order\n{queue}");
}

#[test]
fn play_from_the_page_plays_all_songs_in_order() {
    let _turn = turn_with(torn_compilation);
    let mut app = app(true, false);
    settle(&mut app, 110, 30);
    open_entry(&mut app, "Now Music");
    key(&mut app, KeyCode::Enter);
    settle(&mut app, 110, 30);
    key(&mut app, KeyCode::Enter);
    wait(&mut app, "the first song plays", |app| app.now.title == "Song 1" && app.now.playing);
    key(&mut app, KeyCode::Char('q'));
    let queue = settle(&mut app, 110, 30);
    let at: Vec<usize> = (2..=4).filter_map(|n| queue.find(&format!("Song {n}"))).collect();
    assert_eq!(at.len(), 3, "the rest is up next\n{queue}");
    assert!(at.windows(2).all(|w| w[0] < w[1]), "in order\n{queue}");
    app.api.stop();
}

#[test]
fn a_search_shows_the_compilation_as_one_album() {
    let _turn = turn_with(torn_compilation);
    let mut app = app(true, false);
    settle(&mut app, 110, 30);
    for c in "/Now Music\n".chars() {
        let code = if c == '\n' { KeyCode::Enter } else { KeyCode::Char(c) };
        key(&mut app, code);
    }
    let screen = settle(&mut app, 110, 40);
    let albums = screen.lines().filter(|l| l.contains("Now Music") && l.contains("Various Artists")).count();
    assert_eq!(albums, 1, "{screen}");
    assert!(!screen.contains("Artist 2 ·"), "no part is listed\n{screen}");
}
