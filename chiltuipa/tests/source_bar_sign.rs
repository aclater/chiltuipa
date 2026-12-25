//! The sign of the player bar is the one of the song's own server (#304). The key in a song's address is a
//! hash of sixteen hex digits, not the server's number.

mod common;

use chiltuipa::source_sign::Srv;
use common::{app, text};
use ratatui::backend::TestBackend;
use std::time::Instant;

const N: &str = "\u{FF2E}";
const S: &str = "\u{FF33}";
const SONG: &str = "remote:subsonic/3f9c2a7be41d8056/77";

fn srv(enabled: bool, id: i64, name: &str, product: &str) -> Srv {
    Srv { enabled, id, provider: "subsonic".into(), name: name.into(), icon: "server".into(), product: product.into() }
}

fn bar(servers: Vec<Srv>) -> String {
    let mut app = app(true, false);
    app.now.path = SONG.into();
    app.now.title = "A Song".into();
    app.signs.servers = Some((Instant::now(), servers));
    // Drawn without a tick: the player has nothing, the bar shows what the test says plays.
    let mut screen = ratatui::Terminal::new(TestBackend::new(100, 24)).unwrap();
    screen.draw(|frame| chiltuipa::ui::draw(frame, &mut app)).unwrap();
    let first = text(screen.backend());
    // Drawn again: what was shown is still right.
    screen.draw(|frame| chiltuipa::ui::draw(frame, &mut app)).unwrap();
    assert_eq!(first, text(screen.backend()));
    first
}

#[test]
fn the_one_enabled_server_of_the_provider_gives_the_sign_not_the_provider() {
    // Two entries of one provider, one switched off; the bar is only given "Subsonic".
    let screen = bar(vec![srv(false, 3, "Old", "Navidrome 0.66.0"), srv(true, 5, "Holiday", "Navidrome 0.66.0")]);
    assert!(screen.contains(N), "{screen}");
    assert!(!screen.contains(S), "{screen}");
}

#[test]
fn a_server_of_unknown_product_keeps_the_sign_of_its_name() {
    let screen = bar(vec![srv(false, 3, "Old", "Navidrome 0.66.0"), srv(true, 5, "Shelf", "")]);
    assert!(screen.contains("\u{FF33}") && !screen.contains(N), "{screen}");
}

#[test]
fn with_two_enabled_servers_or_none_read_there_is_the_neutral_sign_and_never_an_s() {
    for servers in [vec![srv(true, 3, "Home", ""), srv(true, 5, "Holiday", "")], Vec::new(), vec![srv(false, 3, "Old", "")]] {
        let screen = bar(servers);
        assert!(!screen.contains(S) && !screen.contains(N), "{screen}");
    }
}

#[test]
fn the_sign_is_made_anew_when_the_servers_come() {
    let mut app = app(true, false);
    app.now.path = SONG.into();
    app.now.title = "A Song".into();
    app.signs.servers = Some((Instant::now(), Vec::new()));
    let mut screen = ratatui::Terminal::new(TestBackend::new(100, 24)).unwrap();
    screen.draw(|frame| chiltuipa::ui::draw(frame, &mut app)).unwrap();
    assert!(!text(screen.backend()).contains(N));
    app.signs.servers = Some((Instant::now(), vec![srv(true, 5, "Holiday", "Navidrome 0.66.0")]));
    screen.draw(|frame| chiltuipa::ui::draw(frame, &mut app)).unwrap();
    assert!(text(screen.backend()).contains(N));
}
