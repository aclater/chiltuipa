//! The sign of the player bar is the one of the song's own server, found by the key in its address (#304).

mod common;

use chiltuipa::source_sign::Srv;
use common::{app, text};
use ratatui::backend::TestBackend;
use std::time::Instant;

const N: &str = "\u{FF2E}";
const S: &str = "\u{FF33}";

fn srv(id: i64, name: &str, product: &str) -> Srv {
    Srv { id, provider: "subsonic".into(), name: name.into(), icon: "server".into(), product: product.into() }
}

fn bar(app: &mut chiltuipa::app::App, servers: Vec<Srv>) -> String {
    app.signs.servers = Some((Instant::now(), servers));
    // Drawn without a tick: the player has nothing, the bar shows what the test says plays.
    let mut screen = ratatui::Terminal::new(TestBackend::new(100, 24)).unwrap();
    screen.draw(|frame| chiltuipa::ui::draw(frame, app)).unwrap();
    text(screen.backend())
}

#[test]
fn the_bar_finds_the_server_by_the_key_in_the_address() {
    let mut app = app(true, false);
    app.now.path = "remote:subsonic/4/77".into();
    app.now.title = "A Song".into();
    // Two Navidrome servers and one of no known product; the bar is given only "Subsonic".
    let screen = bar(&mut app, vec![srv(3, "Home", "Navidrome 0.66.0"), srv(4, "Holiday", "Navidrome 0.66.0"), srv(5, "Shelf", "")]);
    assert!(screen.contains(N), "{screen}");
    assert!(!screen.contains(S), "{screen}");
}

#[test]
fn before_the_servers_are_read_there_is_no_wrong_sign_and_it_is_made_anew() {
    let mut app = app(true, false);
    app.now.path = "remote:subsonic/4/77".into();
    app.now.title = "A Song".into();
    let screen = bar(&mut app, Vec::new());
    assert!(!screen.contains(S) && !screen.contains(N), "{screen}");
    let screen = bar(&mut app, vec![srv(3, "Home", "Navidrome 0.66.0"), srv(4, "Holiday", "Navidrome 0.66.0")]);
    assert!(screen.contains(N), "{screen}");
}

#[test]
fn a_server_of_unknown_product_keeps_the_sign_of_its_name() {
    let mut app = app(true, false);
    app.now.path = "remote:subsonic/5/77".into();
    app.now.title = "A Song".into();
    let screen = bar(&mut app, vec![srv(3, "Home", "Navidrome 0.66.0"), srv(5, "Shelf", "")]);
    assert!(screen.contains("\u{FF33}") && !screen.contains(N), "{screen}");
}
