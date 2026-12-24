//! What a playlist may be called.
//!
//! Invariants: a cleaned name is trimmed, not empty, has no control
//! character (a name typed or pasted may hold a newline or an escape that
//! would reach the terminal when drawn), and is at most [`MAX_NAME`]
//! characters. Cleaning twice gives the same name.

use std::fmt;

/// The longest name, in characters.
pub const MAX_NAME: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameError {
    Empty,
    TooLong,
    Control,
}

impl fmt::Display for NameError {
    /// The English msgids; the caller translates.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            NameError::Empty => "A playlist needs a name",
            NameError::TooLong => "That playlist name is too long",
            NameError::Control => "A playlist name cannot hold control characters",
        })
    }
}

impl std::error::Error for NameError {}

/// The name as it will be kept, or why it cannot be.
pub fn clean(typed: &str) -> Result<String, NameError> {
    let name = typed.trim();
    if name.is_empty() {
        return Err(NameError::Empty);
    }
    if name.chars().any(char::is_control) {
        return Err(NameError::Control);
    }
    if name.chars().count() > MAX_NAME {
        return Err(NameError::TooLong);
    }
    Ok(name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_trimmed() {
        assert_eq!(clean("  Evening  ").as_deref(), Ok("Evening"));
        assert_eq!(clean("   "), Err(NameError::Empty));
        assert_eq!(clean("a\u{1b}[2Jb"), Err(NameError::Control));
        assert_eq!(clean(&"x".repeat(MAX_NAME + 1)), Err(NameError::TooLong));
        assert!(clean(&"夜".repeat(MAX_NAME)).is_ok());
    }
}
