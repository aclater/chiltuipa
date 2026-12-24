//! Moving, removing, playing next and undoing on the queue page, and the playing time it shows.

mod common;

use chiltuipa::app::{App, Item};
use common::{app, settle, turn, wait};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

fn key(app: &mut App, code: KeyCode, mods: KeyModifiers) {
    app.key(KeyEvent::new(code, mods));
}

fn titles(app: &mut App) -> Vec<String> {
    let page = app.queue.as_ref().expect("queue open");
    (0..page.rows.len()).filter_map(|i| app.item_of_queue(i)).collect()
}

/// Plays Morning Field from its first song and opens the queue.
fn queue(app: &mut App) {
    for _ in 0..40 {
        let at = app.page().cursor;
        if matches!(app.item(at), Some(Item::Album(a)) if a.title == "Morning Field") { break; }
        key(app, KeyCode::Down, KeyModifiers::NONE);
    }
    key(app, KeyCode::Enter, KeyModifiers::NONE);
    settle(app, 100, 30);
    key(app, KeyCode::Enter, KeyModifiers::NONE);
    wait(app, "playing", |a| a.now.playing);
    key(app, KeyCode::Char('q'), KeyModifiers::NONE);
    settle(app, 100, 30);
    assert_eq!(titles(app), ["Dew", "Gate", "Lark"]);
}

#[test]
fn move_remove_play_next_and_undo_keep_the_cursor_on_the_row() {
    let _turn = turn();
    let mut app = app(false, false);
    queue(&mut app);
    let screen = settle(&mut app, 100, 30);
    assert!(screen.contains("3 songs"), "the playing time is shown\n{screen}");
    // Lark up above Gate, and back.
    key(&mut app, KeyCode::Down, KeyModifiers::NONE);
    key(&mut app, KeyCode::Down, KeyModifiers::NONE);
    key(&mut app, KeyCode::Up, KeyModifiers::ALT);
    assert_eq!(titles(&mut app), ["Dew", "Lark", "Gate"]);
    assert_eq!(app.queue_cursor_title(), "Lark", "the cursor stays on the moved row");
    key(&mut app, KeyCode::Char('u'), KeyModifiers::NONE);
    assert_eq!(titles(&mut app), ["Dew", "Gate", "Lark"]);
    // The playing row does not move.
    key(&mut app, KeyCode::Up, KeyModifiers::NONE);
    key(&mut app, KeyCode::Up, KeyModifiers::NONE);
    key(&mut app, KeyCode::Down, KeyModifiers::ALT);
    assert_eq!(titles(&mut app)[0], "Dew");
    // Remove Gate, then bring it back in its place.
    key(&mut app, KeyCode::Down, KeyModifiers::NONE);
    key(&mut app, KeyCode::Char('d'), KeyModifiers::NONE);
    assert_eq!(titles(&mut app), ["Dew", "Lark"]);
    key(&mut app, KeyCode::Char('u'), KeyModifiers::NONE);
    assert_eq!(titles(&mut app), ["Dew", "Gate", "Lark"]);
    // Play next: Lark goes right after the playing song.
    key(&mut app, KeyCode::Down, KeyModifiers::NONE);
    key(&mut app, KeyCode::Char('n'), KeyModifiers::NONE);
    assert_eq!(titles(&mut app), ["Dew", "Lark", "Gate"]);
    key(&mut app, KeyCode::Char('u'), KeyModifiers::NONE);
    assert_eq!(titles(&mut app), ["Dew", "Gate", "Lark"]);
}
