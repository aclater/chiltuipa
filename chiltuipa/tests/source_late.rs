//! A service that is ready only after a search was typed is asked once more, and no more than that: the rows
//! come, the place of the listener stays, and nothing asks it again.

mod common;

use common::{app, settle, turn};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

const ID: &str = "com.test.late";

fn plugin() {
    let folder = chilpa_api::Chilpa::plugins_dir().join(ID);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("manifest.json"), format!(r#"{{"id":"{ID}","name":"Late fixture","version":"0.1.0","api_version":1,"kind":"source","runtime":"process","capabilities":[{{"type":"register_source"}},{{"type":"register_panel"}}]}}"#)).unwrap();
    // Ready two seconds late; each answer to a search counts itself in the title.
    let script = r##"#!/usr/bin/bash
n=0
while IFS= read -r line; do
 id=$(printf '%s' "$line" | sed -E 's/.*"id":([0-9]+).*/\1/')
 method=$(printf '%s' "$line" | sed -E 's/.*"method":"([^"]*)".*/\1/')
 case "$method" in
 initialize) sleep 2; result='{"protocol":1,"capabilities":{"search":true,"pages":true,"audio":true},"name":"Late fixture"}' ;;
 search) n=$((n+1)); result='{"tracks":[{"kind":"track","ref":"track:one","title":"Late Song '$n'","artist":"Fixture Band","album":"Fixture Record","duration_ms":30000}],"albums":[{"kind":"album","ref":"album:one","title":"Fixture Record","artist":"Fixture Band"}],"playlists":[{"kind":"playlist","ref":"playlist:one","title":"Fixture List"}]}' ;;
 *) result='{}' ;;
 esac
 printf '{"jsonrpc":"2.0","id":%s,"result":%s}\n' "$id" "$result"
done
"##;
    std::fs::write(folder.join("plugin"), script).unwrap();
    std::fs::set_permissions(folder.join("plugin"), std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn a_service_that_is_ready_late_is_asked_once_more_and_no_more() {
    let _turn = turn();
    plugin();
    let mut app = app(true, false);
    app.api.load_plugins();
    app.api.approve_plugin(ID);
    if app.api.plugins().iter().any(|p| p.id == ID && p.state == "unavailable") {
        let why = app.api.plugins().iter().find(|p| p.id == ID).map(|p| p.problem.clone()).unwrap_or_default();
        assert!(std::env::var_os("CI").is_none(), "the plugin sandbox is not available in CI: {why}");
        eprintln!("skipped: the plugin sandbox is not available here: {why}");
        return;
    }
    for c in "/late\n".chars() {
        let code = if c == '\n' { KeyCode::Enter } else { KeyCode::Char(c) };
        app.key(KeyEvent::new(code, KeyModifiers::NONE));
    }
    let until = Instant::now() + Duration::from_secs(20);
    let mut screen = settle(&mut app, 100, 30);
    while !screen.contains("Late Song") {
        assert!(Instant::now() < until, "the late service's rows never came\n{screen}");
        std::thread::sleep(Duration::from_millis(30));
        screen = settle(&mut app, 100, 30);
    }
    // Nothing asks it a second time: neither the end of the answer nor a quiet wait.
    let quiet = Instant::now() + Duration::from_secs(4);
    while Instant::now() < quiet {
        std::thread::sleep(Duration::from_millis(50));
        screen = settle(&mut app, 100, 30);
    }
    assert!(screen.contains("Late Song 1") && !screen.contains("Late Song 2"), "asked more than once\n{screen}");
}
