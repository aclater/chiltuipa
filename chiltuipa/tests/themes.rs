//! The themes (#25) on the test backend: what each puts on the cells, that the words on the screen are
//! the same in every theme, and the command.

mod common;

use chiltuipa::app::App;
use chiltuipa::ui::theme::{Theme, ALL};
use common::{app, settle, turn};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{backend::TestBackend, style::{Color, Modifier}};

fn press(app: &mut App, keys: &str) {
    for c in keys.chars() {
        let code = match c { '\n' => KeyCode::Enter, '\u{1b}' => KeyCode::Esc, c => KeyCode::Char(c) };
        app.key(KeyEvent::new(code, KeyModifiers::NONE));
    }
}

fn drawn(app: &mut App) -> ratatui::Terminal<TestBackend> {
    let mut screen = ratatui::Terminal::new(TestBackend::new(80, 24)).unwrap();
    app.tick();
    screen.draw(|frame| chiltuipa::ui::draw(frame, app)).unwrap();
    screen
}

#[test]
fn the_words_are_the_same_in_every_theme_and_the_cells_follow_the_theme() {
    let _turn = turn();
    let mut app = app(true, false);
    let plain = settle(&mut app, 80, 24);
    for theme in ALL {
        app.config.theme = theme;
        assert_eq!(settle(&mut app, 80, 24), plain, "{theme:?}: a state must not live in color alone");
        let screen = drawn(&mut app);
        let buffer = screen.backend().buffer();
        let cells: Vec<_> = buffer.content().iter().collect();
        match theme {
            Theme::Terminal => assert!(cells.iter().all(|c| c.bg == Color::Reset), "no background of its own"),
            Theme::None => assert!(cells.iter().all(|c| c.fg == Color::Reset && c.bg == Color::Reset), "no color at all"),
            _ => { let tail = |i: usize| i > 0 && cells[i - 1].symbol().chars().next().is_some_and(|c| unicode_width::UnicodeWidthChar::width(c) == Some(2));
            let bare: Vec<_> = cells.iter().enumerate().filter(|(i, c)| c.bg == Color::Reset && !tail(*i)).map(|(i, c)| (i % 80, i / 80, c.symbol())).collect(); assert!(bare.is_empty(), "{theme:?} leaves {bare:?}") }
        }
        let marked = cells.iter().any(|c| c.modifier.contains(Modifier::REVERSED) || c.bg != cells[0].bg || theme == Theme::Terminal);
        assert!(marked || theme == Theme::None, "{theme:?}: the chosen row is marked");
    }
}

#[test]
fn no_color_turns_every_theme_off() {
    let _turn = turn();
    let mut app = app(false, false);
    for theme in ALL {
        app.config.theme = theme;
        let screen = drawn(&mut app);
        assert!(screen.backend().buffer().content().iter().all(|c| c.fg == Color::Reset && c.bg == Color::Reset), "{theme:?}");
    }
}

#[test]
fn the_theme_command_sets_says_and_refuses() {
    let _turn = turn();
    let mut app = app(true, false);
    press(&mut app, ":theme high-contrast\n");
    assert_eq!(app.config.theme, Theme::HighContrast);
    assert!(settle(&mut app, 80, 24).contains("Theme: high-contrast"));
    press(&mut app, ":theme pink\n");
    assert_eq!(app.config.theme, Theme::HighContrast, "a bad name changes nothing");
    assert!(settle(&mut app, 80, 24).contains("dark, light"));
    press(&mut app, "\u{1b}:theme\n");
    assert!(settle(&mut app, 80, 24).contains("Theme: high-contrast"));
}
