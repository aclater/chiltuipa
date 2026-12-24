//! Key events and shortcut texts: translated or refused, never a panic.
#![no_main]

use chiltuipa::keys::{plain_terminal_sends, same_byte, to_qt};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use libfuzzer_sys::{arbitrary::Unstructured, fuzz_target};

fn code(u: &mut Unstructured) -> Option<KeyCode> {
    Some(match u.arbitrary::<u8>().ok()? % 14 {
        0 | 1 | 2 => KeyCode::Char(u.arbitrary().ok()?),
        3 => KeyCode::F(u.arbitrary().ok()?),
        4 => KeyCode::Esc,
        5 => KeyCode::Tab,
        6 => KeyCode::BackTab,
        7 => KeyCode::Backspace,
        8 => KeyCode::Enter,
        9 => KeyCode::Left,
        10 => KeyCode::Down,
        11 => KeyCode::Delete,
        12 => KeyCode::Home,
        _ => KeyCode::Null,
    })
}

fuzz_target!(|data: &[u8]| {
    let mut u = Unstructured::new(data);
    let Some(code) = code(&mut u) else { return };
    let Ok(bits) = u.arbitrary::<u8>() else { return };
    let event = KeyEvent::new(code, KeyModifiers::from_bits_truncate(bits));
    if let Some(key) = to_qt(&event) {
        assert!(key.key >= 0);
        if let KeyCode::Char(typed) = code {
            assert_eq!(key.text, typed.to_string());
        }
    }
    if let Some(other) = same_byte(&event) {
        let _ = to_qt(&other);
    }
    let rest = u.take_rest();
    let _ = plain_terminal_sends(&String::from_utf8_lossy(rest));
});
