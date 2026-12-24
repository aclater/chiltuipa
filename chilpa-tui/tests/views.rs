//! Each view on ratatui's test backend, over a real facade and library.

mod common;

use chilpa_tui::app::App;
use common::{app, settle, turn, wait};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

fn press(app: &mut App, keys: &str) {
    for c in keys.chars() {
        let code = match c { '\n' => KeyCode::Enter, '\t' => KeyCode::Tab, '\u{1b}' => KeyCode::Esc, c => KeyCode::Char(c) };
        app.key(KeyEvent::new(code, KeyModifiers::NONE));
    }
}

fn shows(screen: &str, words: &[&str]) {
    for word in words {
        assert!(screen.contains(word), "{word:?} is not on\n{screen}");
    }
}

/// The test backend gives a wide sign and then a blank cell.
fn wide(text: &str) -> String {
    text.chars().map(|c| format!("{c} ")).collect::<String>().trim_end().to_string()
}

#[test]
fn the_library_lists_albums_artists_and_tracks() {
    let _turn = turn();
    let mut app = app(true, true);
    let albums = settle(&mut app, 80, 24);
    shows(&albums, &["Albums", "Artists", "Tracks", "Morning Field", "Stones", "Anna Bell", "2020", "Nothing playing"]);
    press(&mut app, "gt");
    shows(&settle(&mut app, 80, 24), &["Anna Bell", "1 album", &wide("夜の庭園")]);
    press(&mut app, "gt");
    shows(&settle(&mut app, 80, 24), &["Dew", "Gate", "Lark", "Moss", "0:30", "WAV"]);
    press(&mut app, "gT");
    press(&mut app, "\n");
    shows(&settle(&mut app, 80, 24), &["Morning Field"]);
    press(&mut app, "h");
    shows(&settle(&mut app, 80, 24), &["1 album"]);
}

#[test]
fn a_record_opens_plays_seeks_and_moves_on() {
    let _turn = turn();
    let mut app = app(true, true);
    press(&mut app, "\n");
    let page = settle(&mut app, 80, 24);
    shows(&page, &[" 1  Dew", " 2  Gate", " 3  Lark"]);
    press(&mut app, "j\n");
    wait(&mut app, "the second track plays", |app| app.now.playing && app.now.title == "Gate" && app.now.seconds >= 1.0);
    let playing = settle(&mut app, 80, 24);
    shows(&playing, &["▶ Gate", "Anna Bell · Morning Field", "WAV", "Unchanged samples", "2/3", "0:30"]);
    assert!(app.now.bit_perfect);

    press(&mut app, " ");
    wait(&mut app, "paused", |app| app.now.paused);
    shows(&settle(&mut app, 80, 24), &["‖ Gate"]);
    press(&mut app, " ");
    press(&mut app, ":seek 20\n");
    wait(&mut app, "sought", |app| app.now.seconds >= 20.0);
    app.run("playback.volumeDown", &serde_json::Value::Null);
    wait(&mut app, "the verdict follows the volume", |app| app.verdict.status == "processed");
    shows(&settle(&mut app, 80, 24), &["volume 95%", "Processing active: Volume"]);
    // By default Back restarts a track that is past its first second.
    press(&mut app, ":set playback.backButton previous\n:vol 100\n:next\n");
    wait(&mut app, "the third track plays", |app| app.now.title == "Lark" && app.now.playing);
    app.run("playback.prev", &serde_json::Value::Null);
    wait(&mut app, "back", |app| app.now.title == "Gate" && app.now.playing);

    press(&mut app, "q");
    shows(&settle(&mut app, 80, 24), &["Queue", "Now playing", "Gate", "Up next", "Lark", "History", "Dew"]);
    press(&mut app, "q");
    press(&mut app, "z");
    shows(&settle(&mut app, 80, 24), &["Gate", "Morning Field", "Unchanged samples"]);
    app.key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert!(!app.immersive);
    press(&mut app, "L");
    shows(&settle(&mut app, 80, 24), &["No lyrics"]);
    app.api.stop();
}

#[test]
fn search_filter_help_and_errors_come_from_the_command_line() {
    let _turn = turn();
    let mut app = app(true, true);
    press(&mut app, "/");
    assert_eq!(app.command.as_ref().unwrap().text, "search ", "vi searches from the command line, as on the desktop");
    press(&mut app, "lantern\n");
    shows(&settle(&mut app, 80, 24), &["Tracks", "Lantern"]);
    press(&mut app, ":filter artist:\"Anna Bell\"\n");
    let left = settle(&mut app, 80, 24);
    shows(&left, &["filter artist:", "Morning Field"]);
    assert!(!left.contains("Stones"), "{left}");
    press(&mut app, ":filter\n");
    shows(&settle(&mut app, 80, 24), &["Stones"]);
    press(&mut app, ":se\t");
    shows(&settle(&mut app, 80, 24), &[":search", ":seek", ":set "]);
    press(&mut app, "\u{1b}:nonsense\n");
    shows(&settle(&mut app, 80, 24), &["Unknown command; enter :help."]);
    press(&mut app, "\u{1b}:help seek\n");
    shows(&settle(&mut app, 80, 24), &[":seek seconds | +seconds | mm:ss"]);
    app.key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    press(&mut app, "?");
    shows(&settle(&mut app, 100, 40), &["Keyboard Shortcuts", "Playback", "Play / Pause", "Space", "Volume Up", "Shift + K"]);
    app.key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert!(app.sheet.is_none());
}

#[test]
fn the_menu_of_a_track_queues_it() {
    let _turn = turn();
    let mut app = app(true, true);
    press(&mut app, "gtgt");
    settle(&mut app, 80, 24);
    press(&mut app, "o");
    shows(&settle(&mut app, 80, 24), &["Play now", "Add to queue", "Play next", "Go to album"]);
    press(&mut app, "j\n");
    settle(&mut app, 80, 24);
    assert!(app.menu.is_none());
    press(&mut app, "q");
    shows(&settle(&mut app, 80, 24), &["Dew"]);
    app.api.stop();
}

#[test]
fn counts_and_jumps_move_the_cursor() {
    let _turn = turn();
    let mut app = app(true, false);
    press(&mut app, "gtgt");
    settle(&mut app, 80, 24);
    press(&mut app, "3j");
    assert_eq!(app.page().cursor, 3);
    press(&mut app, "G");
    assert_eq!(app.page().cursor, 5);
    press(&mut app, "gg");
    assert_eq!(app.page().cursor, 0);
}

#[test]
fn it_holds_without_color_or_art_and_at_any_size() {
    let _turn = turn();
    for (color, art) in [(true, true), (true, false), (false, false)] {
        let mut app = app(color, art);
        for view in ["", "gt", "gt", "q", "q", "z", "z", "?", "\u{1b}", ":", "\u{1b}"] {
            press(&mut app, view);
            for (width, height) in [(80, 24), (10, 3), (20, 8), (40, 12), (63, 20), (64, 9), (200, 60), (300, 20), (30, 100)] {
                let screen = settle(&mut app, width, height);
                assert_eq!(screen.lines().count(), usize::from(height));
            }
        }
        if !color {
            let mut screen = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
            screen.draw(|frame| chilpa_tui::ui::draw(frame, &mut app)).unwrap();
            let plain = screen.backend().buffer().content.iter().all(|cell| cell.fg == ratatui::style::Color::Reset && cell.bg == ratatui::style::Color::Reset);
            assert!(plain, "a color got through NO_COLOR");
        }
    }
}

#[test]
fn a_cover_is_drawn_beside_the_list() {
    let _turn = turn();
    let mut app = app(true, true);
    settle(&mut app, 80, 24);
    let (path, at) = app.drawn.first().cloned().expect("a cover");
    assert!(!path.is_empty());
    assert_eq!((at.width, at.height), (32, 16), "square, in cells of 10x20");
    assert_eq!(at.right(), 79);
}
