//! `:set` on the two switches of Chilpa's online services says why they are held off and writes nothing (#319).

mod common;

use common::{app, settle, turn};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

fn files(root: &std::path::Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let mut all = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if entry.file_type().unwrap().is_dir() { stack.push(entry.path()) } else { all.push((entry.path(), std::fs::read(entry.path()).unwrap_or_default())) }
        }
    }
    all.sort();
    all
}

#[test]
fn set_on_the_held_off_switches_says_why_and_writes_no_file() {
    let turn = turn();
    let mut app = app(false, false);
    chilpa_api::settle_preferences(std::time::Duration::from_secs(5));
    let before = files(&turn.join("config"));
    for line in [":set integrations.proxy.enabled true\n", ":set integrations.proxy.enabled=true\n", ":set integrations.lyrics.service on\n"] {
        for c in line.chars() {
            app.key(KeyEvent::new(if c == '\n' { KeyCode::Enter } else { KeyCode::Char(c) }, KeyModifiers::NONE));
        }
        let screen = settle(&mut app, 160, 24);
        assert!(screen.contains("meant for Chilpa's own builds"), "{line}: the reason is shown:\n{screen}");
        app.key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    }
    chilpa_api::settle_preferences(std::time::Duration::from_secs(5));
    assert_eq!(files(&turn.join("config")), before, "the settings were written");
}
