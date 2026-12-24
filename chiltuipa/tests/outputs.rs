//! The outputs page lists what the facade lists, switches with one key, and shows
//! the words the engine gives; nothing here plays a sound (the file output is used).

mod common;

use common::{app, settle, turn};
use chiltuipa::app::App;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

fn press(app: &mut App, code: KeyCode) {
    app.key(KeyEvent::new(code, KeyModifiers::NONE));
}

fn open(app: &mut App) {
    // The stacks answer on a thread of their own; the page is read once they have.
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !app.api.outputs_listed() && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    app.run("commands.open", &serde_json::Value::Null);
    ":outputs".chars().skip(1).for_each(|c| press(app, KeyCode::Char(c)));
    press(app, KeyCode::Enter);
    assert!(app.outputs.is_some(), "the outputs page did not open");
}

#[test]
fn the_page_lists_the_stacks_and_the_route_as_the_engine_reports_them() {
    let _turn = turn();
    let mut app = app(true, false);
    open(&mut app);
    let screen = settle(&mut app, 100, 30);
    let (device, route) = app.api.output_route();
    assert!(screen.contains("Outputs") && screen.contains("> "), "{screen}");
    assert!(screen.contains(&route) && screen.contains(&device), "{screen}");
    for stack in app.api.stacks() {
        assert!(screen.contains(&stack.label), "{} missing:\n{screen}", stack.label);
    }
}

#[test]
fn enter_uses_the_output_under_the_cursor_and_the_page_follows() {
    let _turn = turn();
    let mut app = app(true, false);
    open(&mut app);
    assert!(app.outputs.as_ref().unwrap().count() >= 1, "no output at all");
    let want = app.outputs.as_ref().unwrap().current().unwrap().id.clone();
    press(&mut app, KeyCode::Enter);
    let screen = settle(&mut app, 100, 30);
    assert_eq!(app.api.chosen_output().0, want);
    assert!(screen.contains("in use"), "{screen}");
    press(&mut app, KeyCode::Esc);
    assert!(app.outputs.is_none());
}
