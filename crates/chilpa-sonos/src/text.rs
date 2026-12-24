//! Text a speaker sends is untrusted: it is shown on a terminal and in lists, so it is cut short and stripped of everything that is not
//! printable before anything else sees it.

/// The longest room or model name kept, in characters.
pub const NAME_CHARS: usize = 64;

/// `text` with control characters (escape codes included), bidirectional overrides and zero-width characters removed, runs of white space
/// folded into one space, the ends trimmed, and at most `max_chars` characters kept.
pub fn clean(text: &str, max_chars: usize) -> String {
    let mut out = String::new();
    let mut count = 0;
    for c in text.chars() {
        if count >= max_chars { break; }
        if c.is_whitespace() {
            if !out.is_empty() && !out.ends_with(' ') { out.push(' '); count += 1; }
        } else if !hidden(c) { out.push(c); count += 1; }
    }
    out.truncate(out.trim_end().len());
    out
}
fn hidden(c: char) -> bool {
    c.is_control() || matches!(c, '\u{061C}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}' | '\u{FFF9}'..='\u{FFFB}')
}
/// An identifier the speaker names itself with: letters, digits, `_`, `-` and `.`, at most 64 bytes. Anything else is no identifier.
pub fn identifier(text: &str) -> Option<&str> {
    let text = text.trim();
    (!text.is_empty() && text.len() <= 64 && text.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn escape_codes_and_overrides_go() {
        assert_eq!(clean("Kitchen\u{1b}[31m\u{202e}red", 64), "Kitchen[31mred");
        assert_eq!(clean("  a \n\t b  ", 64), "a b");
        assert_eq!(clean("\u{9b}31m", 64), "31m");
    }
    #[test]
    fn length_is_in_characters() {
        assert_eq!(clean("ääää", 2), "ää");
        assert_eq!(clean("", 5), "");
    }
    #[test]
    fn identifiers() {
        assert_eq!(identifier(" RINCON_000E58A1B2C301400 "), Some("RINCON_000E58A1B2C301400"));
        assert_eq!(identifier("a b"), None);
        assert_eq!(identifier(&"a".repeat(65)), None);
        assert_eq!(identifier("\u{1b}"), None);
    }
}
