//! Keys typed while the terminal is being asked a question.
//!
//! `term::ask` reads the answers from the terminal by hand, and the user's
//! keys arrive on the same line. The bytes are split here: what the terminal
//! answered goes to be read as answers, everything else is kept and handed to
//! the event loop as key events, in the order they were typed.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::sync::Mutex;

/// Bytes of keys read while asking, not yet given to the event loop.
static KEPT: Mutex<Vec<u8>> = Mutex::new(Vec::new());

/// Keeps bytes of keys for `take`.
pub fn keep(bytes: &[u8]) {
    if let Ok(mut kept) = KEPT.lock() {
        // A held key cannot pile up without end.
        if kept.len() + bytes.len() <= 4096 {
            kept.extend_from_slice(bytes);
        }
    }
}

/// The keys kept since the last call.
pub fn take() -> Vec<KeyEvent> {
    let bytes = KEPT.lock().map(|mut kept| std::mem::take(&mut *kept)).unwrap_or_default();
    keys_from_bytes(&bytes)
}

/// The end of the escape sequence that starts at `at` (a byte after it), or
/// None when the bytes stop inside it.
fn sequence_end(bytes: &[u8], at: usize) -> Option<usize> {
    match *bytes.get(at + 1)? {
        // CSI: parameters, intermediates, one final byte.
        b'[' => bytes[at + 2..].iter().position(|b| (0x40..=0x7e).contains(b)).map(|n| at + 3 + n),
        // DCS and OSC: up to ST (ESC \) or BEL.
        b'P' | b']' => {
            let mut i = at + 2;
            while i < bytes.len() {
                match bytes[i] {
                    0x07 => return Some(i + 1),
                    0x1b if bytes.get(i + 1) == Some(&b'\\') => return Some(i + 2),
                    0x1b if i + 1 >= bytes.len() => return None,
                    _ => i += 1,
                }
            }
            None
        }
        // SS3: one more byte.
        b'O' => (bytes.len() > at + 2).then_some(at + 3),
        // Alt and a key, or a lone ESC followed by a key.
        _ => Some(at + 2),
    }
}

/// Whether a whole escape sequence is one of the terminal's answers to the
/// questions of `term::ask`: name, background, size in pixels, size in cells
/// and Device Attributes.
fn is_answer(sequence: &[u8]) -> bool {
    match sequence {
        [0x1b, b'P', b'>', b'|', ..] => true,
        [0x1b, b']', b'1', b'1', b';', ..] => true,
        [0x1b, b'[', b'?', .., b'c'] => true,
        [0x1b, b'[', b'4' | b'8', b';', rest @ .., b't'] => {
            rest.iter().all(|b| b.is_ascii_digit() || *b == b';')
        }
        _ => false,
    }
}

/// Splits what was read into the terminal's answers and the rest. Both keep
/// their order; the rest still holds the keys' own escape sequences whole,
/// and a sequence cut at the end stays with the part it was in.
pub fn split_answers(said: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let (mut answers, mut rest) = (Vec::new(), Vec::new());
    let mut i = 0;
    while i < said.len() {
        if said[i] != 0x1b {
            rest.push(said[i]);
            i += 1;
            continue;
        }
        match sequence_end(said, i) {
            Some(end) if is_answer(&said[i..end]) => {
                answers.extend_from_slice(&said[i..end]);
                i = end;
            }
            Some(end) => {
                rest.extend_from_slice(&said[i..end]);
                i = end;
            }
            None => {
                // Cut off: an answer in the making when it starts like one.
                let tail = &said[i..];
                let answer = tail.starts_with(b"\x1bP>|") || tail.starts_with(b"\x1b]11;") || tail.starts_with(b"\x1b[?") || tail.starts_with(b"\x1b[4;") || tail.starts_with(b"\x1b[8;");
                if answer { answers.extend_from_slice(tail) } else { rest.extend_from_slice(tail) }
                break;
            }
        }
    }
    (answers, rest)
}

/// The key events of bytes a terminal sent for keys: text, Enter, Tab,
/// Backspace, Ctrl and a letter, Alt and a key, the arrows and the other
/// cursor keys, and `CSI u`. A sequence not known, or cut off, gives nothing;
/// a lone ESC at the end is the Escape key.
pub fn keys_from_bytes(bytes: &[u8]) -> Vec<KeyEvent> {
    let mut keys = Vec::new();
    let mut i = 0;
    let key = |code, modifiers| KeyEvent::new(code, modifiers);
    while i < bytes.len() {
        let b = bytes[i];
        match b {
            0x1b if i + 1 == bytes.len() => {
                keys.push(key(KeyCode::Esc, KeyModifiers::NONE));
                i += 1;
            }
            0x1b => {
                let Some(end) = sequence_end(bytes, i) else { break };
                let sequence = &bytes[i..end];
                match sequence {
                    [0x1b, b'[', body @ .., last] => keys.extend(csi_key(body, *last)),
                    [0x1b, b'O', last] => keys.extend(csi_key(&[], *last)),
                    [0x1b, b'P' | b']', ..] => {}
                    [0x1b, other] => {
                        // Alt and a key.
                        let inner = keys_from_bytes(&[*other]);
                        keys.extend(inner.into_iter().map(|k| key(k.code, k.modifiers | KeyModifiers::ALT)));
                    }
                    _ => {}
                }
                i = end;
            }
            b'\r' | b'\n' => {
                keys.push(key(KeyCode::Enter, KeyModifiers::NONE));
                i += 1;
            }
            b'\t' => {
                keys.push(key(KeyCode::Tab, KeyModifiers::NONE));
                i += 1;
            }
            0x7f | 0x08 => {
                keys.push(key(KeyCode::Backspace, KeyModifiers::NONE));
                i += 1;
            }
            0x00 => {
                keys.push(key(KeyCode::Char(' '), KeyModifiers::CONTROL));
                i += 1;
            }
            0x01..=0x1a => {
                keys.push(key(KeyCode::Char((b + 0x60) as char), KeyModifiers::CONTROL));
                i += 1;
            }
            0x1c..=0x1f => i += 1,
            _ => {
                let length = match b {
                    0xc0..=0xdf => 2,
                    0xe0..=0xef => 3,
                    0xf0..=0xf7 => 4,
                    _ => 1,
                };
                match bytes.get(i..i + length).and_then(|part| std::str::from_utf8(part).ok()).and_then(|text| text.chars().next()) {
                    Some(c) => {
                        let shift = if c.is_uppercase() { KeyModifiers::SHIFT } else { KeyModifiers::NONE };
                        keys.push(key(KeyCode::Char(c), shift));
                        i += length;
                    }
                    None => i += 1,
                }
            }
        }
    }
    keys
}

fn csi_key(body: &[u8], last: u8) -> Option<KeyEvent> {
    let text = std::str::from_utf8(body).ok()?;
    let mut numbers = text.split(';').map(|part| part.parse::<u32>().ok());
    let first = numbers.next().flatten();
    let modifiers = numbers.next().flatten().map(|m| m.saturating_sub(1)).unwrap_or(0);
    let mut mods = KeyModifiers::NONE;
    if modifiers & 1 != 0 { mods |= KeyModifiers::SHIFT }
    if modifiers & 2 != 0 { mods |= KeyModifiers::ALT }
    if modifiers & 4 != 0 { mods |= KeyModifiers::CONTROL }
    let code = match last {
        b'A' => KeyCode::Up,
        b'B' => KeyCode::Down,
        b'C' => KeyCode::Right,
        b'D' => KeyCode::Left,
        b'H' => KeyCode::Home,
        b'F' => KeyCode::End,
        b'Z' => return Some(KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT)),
        b'~' => match first? {
            1 | 7 => KeyCode::Home,
            2 => KeyCode::Insert,
            3 => KeyCode::Delete,
            4 | 8 => KeyCode::End,
            5 => KeyCode::PageUp,
            6 => KeyCode::PageDown,
            _ => return None,
        },
        b'u' => match first? {
            13 => KeyCode::Enter,
            9 => KeyCode::Tab,
            27 => KeyCode::Esc,
            127 => KeyCode::Backspace,
            c => KeyCode::Char(char::from_u32(c)?),
        },
        _ => return None,
    };
    Some(KeyEvent::new(code, mods))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANSWER: &[u8] = b"\x1bP>|VTE(8401)\x1b\\\x1b]11;rgb:1e1e/1e1e/2020\x1b\\\x1b[4;748;1100t\x1b[8;34;110t\x1b[?61;1;21;22;28c";

    fn chars(keys: &[KeyEvent]) -> String {
        keys.iter().filter_map(|k| if let KeyCode::Char(c) = k.code { Some(c) } else { None }).collect()
    }

    #[test]
    fn keys_before_between_and_after_the_answer_are_kept_in_order() {
        // Keys cannot sit inside one sequence, so they go between sequences.
        let (first, second) = ANSWER.split_at(ANSWER.iter().position(|b| *b == b']').unwrap() - 1);
        let mut said2 = b"ab".to_vec();
        said2.extend_from_slice(first);
        said2.extend_from_slice(b"cd");
        said2.extend_from_slice(second);
        said2.extend_from_slice(b"ef");
        let (answers, rest) = split_answers(&said2);
        assert_eq!(answers, ANSWER);
        assert_eq!(rest, b"abcdef");
        assert_eq!(chars(&keys_from_bytes(&rest)), "abcdef");
    }

    #[test]
    fn the_answer_alone_leaves_no_key() {
        let (answers, rest) = split_answers(ANSWER);
        assert_eq!((answers.as_slice(), rest.len()), (ANSWER, 0));
    }

    #[test]
    fn arrows_and_other_keys_typed_meanwhile_stay_whole() {
        let mut said = b"\x1b[A".to_vec();
        said.extend_from_slice(ANSWER);
        said.extend_from_slice(b"\x1b[5~\x1bOB\r");
        let (answers, rest) = split_answers(&said);
        assert_eq!(answers, ANSWER);
        let codes: Vec<KeyCode> = keys_from_bytes(&rest).iter().map(|k| k.code).collect();
        assert_eq!(codes, [KeyCode::Up, KeyCode::PageUp, KeyCode::Down, KeyCode::Enter]);
    }

    #[test]
    fn a_sequence_cut_at_the_end_is_not_a_key_and_a_lone_escape_is() {
        assert_eq!(keys_from_bytes(b"a\x1b[").len(), 1);
        assert_eq!(keys_from_bytes(b"a\x1b[1;").len(), 1);
        assert_eq!(keys_from_bytes(b"a\x1b")[1].code, KeyCode::Esc);
        // A cut answer is still an answer, a cut key sequence stays with the keys.
        assert_eq!(split_answers(b"a\x1b[?61;1"), (b"\x1b[?61;1".to_vec(), b"a".to_vec()));
        assert_eq!(split_answers(b"a\x1b[1;"), (Vec::new(), b"a\x1b[1;".to_vec()));
    }

    #[test]
    fn text_and_controls_are_read_as_keys() {
        let keys = keys_from_bytes("é\x03\x1bx".as_bytes());
        assert_eq!(keys[0].code, KeyCode::Char('é'));
        assert_eq!((keys[1].code, keys[1].modifiers), (KeyCode::Char('c'), KeyModifiers::CONTROL));
        assert_eq!((keys[2].code, keys[2].modifiers), (KeyCode::Char('x'), KeyModifiers::ALT));
    }

    #[test]
    fn kept_bytes_are_given_once() {
        keep(b"q");
        assert_eq!(chars(&take()), "q");
        assert!(take().is_empty());
    }
}
