//! The pages of the program in one window: whichever is opened from whichever other, or from the cover
//! view, it is the one seen, it alone takes the keys and the mouse, and Escape goes back.

mod common;

use chiltuipa::app::App;
use common::{app, settle, turn, wait};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};

const PAGES: [&str; 4] = ["Settings", "Outputs", "Plugins", "Lyrics"];

fn press(app: &mut App, code: KeyCode) {
    app.key(KeyEvent::new(code, KeyModifiers::NONE));
}

fn typed(app: &mut App, text: &str) {
    text.chars().for_each(|c| press(app, KeyCode::Char(c)));
}

fn mouse(app: &mut App, kind: MouseEventKind, column: u16, row: u16) -> bool {
    app.mouse(MouseEvent { kind, column, row, modifiers: KeyModifiers::NONE })
}

fn click(app: &mut App, column: u16, row: u16) -> bool {
    mouse(app, MouseEventKind::Down(MouseButton::Left), column, row)
}

fn open(app: &mut App, page: &str) {
    match page {
        "Settings" => app.open_settings(),
        "Outputs" => app.open_outputs(),
        "Plugins" => app.open_plugins(),
        _ => app.open_lyrics(),
    }
}

/// The page the state says is on top.
fn on_top(app: &App) -> &'static str {
    let open = [app.settings.is_some(), app.outputs.is_some(), app.plugins.is_some()];
    assert!(open.iter().filter(|o| **o).count() <= 1, "two pages open at once: {open:?}");
    match (&app.sheet, open) {
        (Some(sheet), _) if sheet.title == "Lyrics" => "Lyrics",
        (Some(_), _) => "a sheet",
        (None, [true, _, _]) => "Settings",
        (None, [_, true, _]) => "Outputs",
        (None, [_, _, true]) => "Plugins",
        _ => "",
    }
}

fn install() {
    let root = chilpa_api::Chilpa::plugins_dir();
    for id in ["app.example.first", "app.example.second"] {
        std::fs::create_dir_all(root.join(id)).unwrap();
        let manifest = format!(r#"{{"id":"{id}","name":"{id}","version":"1.0.0","api_version":1,"kind":"source","runtime":"process","capabilities":[{{"type":"register_source"}}]}}"#);
        std::fs::write(root.join(id).join("manifest.json"), manifest).unwrap();
    }
}

/// The window with the tracks as the page under everything, the cursor on its second row.
fn window() -> App {
    let mut app = app(true, true);
    // Not the home page: its rows arrive by themselves and may move its cursor.
    for _ in 0..4 {
        if app.tabs.current().screen != chilpa_api::navigation::Screen::Tracks {
            typed(&mut app, "gt");
        }
    }
    assert_eq!(app.tabs.current().screen, chilpa_api::navigation::Screen::Tracks);
    settle(&mut app, 100, 30);
    press(&mut app, KeyCode::Down);
    assert_eq!(app.page().cursor, 1);
    app
}

#[test]
fn a_page_opened_from_any_other_or_from_the_cover_is_the_only_one_seen_and_escape_goes_back() {
    let _turn = turn();
    install();
    for from in ["the cover", "Settings", "Outputs", "Plugins", "Lyrics"] {
        for page in PAGES.into_iter().filter(|page| *page != from) {
            let what = format!("{page} from {from}");
            let mut app = window();
            let under = (app.tabs.current().screen, app.page().cursor);
            if from == "the cover" {
                app.immersive = true;
            } else {
                open(&mut app, from);
                settle(&mut app, 100, 30);
                assert_eq!(on_top(&app), from);
            }
            open(&mut app, page);
            let screen = settle(&mut app, 100, 30);
            assert_eq!(on_top(&app), page, "{what}");
            assert!(screen.contains(page), "{what} is not on the screen:\n{screen}");
            // The keys and the wheel go to it and not to the list under it.
            for code in [KeyCode::Down, KeyCode::Down, KeyCode::Up, KeyCode::Char('3')] {
                press(&mut app, code);
            }
            for _ in 0..3 {
                mouse(&mut app, MouseEventKind::ScrollDown, 10, 8);
            }
            app.wheel();
            click(&mut app, 10, 3);
            assert_eq!((app.tabs.current().screen, app.page().cursor), under, "{what}: the list under it moved");
            assert!(!app.now.playing, "{what}: something under it was played");
            assert_eq!(on_top(&app), page, "{what}");
            press(&mut app, KeyCode::Esc);
            let back = on_top(&app);
            // The lyrics lie above the page they were opened from; a page takes the place of the one before it.
            assert_eq!(back, if page == "Lyrics" && from != "the cover" { from } else { "" }, "{what}: after Escape");
            // The lyrics go back to the cover view; the other pages leave it when they open.
            assert_eq!(app.immersive, page == "Lyrics" && from == "the cover", "{what}: after Escape");
            settle(&mut app, 100, 30);
        }
    }
}

#[test]
fn the_outputs_are_no_longer_watched_when_another_page_takes_the_place() {
    let _turn = turn();
    let mut app = window();
    for page in ["Settings", "Plugins"] {
        app.open_outputs();
        assert!(app.outputs_watched);
        open(&mut app, page);
        assert!(!app.outputs_watched && app.outputs.is_none(), "{page}");
    }
}

#[test]
fn the_help_opened_over_the_plugins_is_seen_and_closing_it_shows_them_again() {
    let _turn = turn();
    install();
    let mut app = window();
    app.open_plugins();
    press(&mut app, KeyCode::Char('?'));
    let screen = settle(&mut app, 100, 30);
    assert_eq!(on_top(&app), "a sheet");
    assert!(screen.contains("Keyboard Shortcuts"), "{screen}");
    press(&mut app, KeyCode::Esc);
    assert_eq!(on_top(&app), "Plugins");
}

fn selected(screen: &str) -> (usize, String) {
    screen.lines().enumerate().find(|(_, line)| line.starts_with("> ")).map(|(y, line)| (y, line[2..].trim().to_string())).expect(screen)
}

#[test]
fn a_click_selects_the_row_it_is_on_a_second_is_enter_and_a_heading_does_nothing() {
    let _turn = turn();
    install();
    let mut app = window();
    app.open_settings();
    let screen = settle(&mut app, 100, 30);
    let (at, first) = selected(&screen);
    // The line above the first row is its heading.
    click(&mut app, 10, at as u16 - 1);
    assert_eq!(selected(&settle(&mut app, 100, 30)).1, first);
    click(&mut app, 10, at as u16 + 2);
    let after = settle(&mut app, 100, 30);
    assert_eq!(selected(&after).0, at + 2, "{after}");
    let key = app.settings.as_ref().unwrap().current().unwrap().key.clone();
    click(&mut app, 10, at as u16 + 1);
    assert_ne!(app.settings.as_ref().unwrap().current().unwrap().key, key, "a click moves it back up too");

    // Two clicks at once on a plugin ask what Enter asks; while it asks, a click answers nothing.
    app.open_plugins();
    wait(&mut app, "both plugins listed", |a| a.plugins.as_ref().is_some_and(|p| p.count() == 2));
    let (at, _) = selected(&settle(&mut app, 100, 30));
    std::thread::sleep(std::time::Duration::from_millis(500));
    click(&mut app, 10, at as u16);
    assert!(!app.plugins.as_ref().unwrap().asking(), "one click only selects");
    click(&mut app, 10, at as u16);
    wait(&mut app, "the question", |a| a.plugins.as_ref().is_some_and(|p| p.allowing()));
    settle(&mut app, 100, 30);
    assert!(!click(&mut app, 10, 3));
    assert!(!click(&mut app, 14, 0), "a tab does not take the question away either");
    assert!(app.plugins.as_ref().is_some_and(|p| p.allowing()));
}

#[test]
fn a_question_of_the_settings_is_not_cancelled_or_answered_by_the_mouse() {
    let _turn = turn();
    let mut app = window();
    app.open_settings();
    typed(&mut app, "/rescan");
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Enter);
    settle(&mut app, 100, 30);
    let asks = |app: &App| app.settings.as_ref().is_some_and(|p| p.mode() == chilpa_settings::Mode::Ask);
    assert!(asks(&app), "the button did not ask");
    click(&mut app, 10, 2);
    mouse(&mut app, MouseEventKind::ScrollDown, 10, 3);
    app.wheel();
    assert!(asks(&app));
}

#[test]
fn a_click_on_a_tab_leaves_the_page_and_opens_the_tab() {
    let _turn = turn();
    let mut app = window();
    for page in ["Settings", "Outputs", "Plugins"] {
        open(&mut app, page);
        let screen = settle(&mut app, 100, 30);
        let column = screen.lines().next().unwrap().find("Artists").unwrap() as u16 + 1;
        assert!(click(&mut app, column, 0), "{page}");
        assert_eq!(on_top(&app), "", "{page}");
        assert_eq!(app.tabs.current().screen, chilpa_api::navigation::Screen::Artists, "{page}");
    }
}
