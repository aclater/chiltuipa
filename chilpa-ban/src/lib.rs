//! Whether a song names somebody on a list of artists, by the names already in hand.
//!
//! Chilpa compares names without case and accents only; this also knows "The Fen" and "Fen, The", letters like
//! "ø" and "ß", and the kinds of quotes and dashes as one name ([`key`]). The list is Chilpa's and nothing here
//! keeps one: the caller gives the names on it.
//!
//! Invariants: names are compared as a whole and never in part, so a short name never hits a longer one; with nobody
//! on the list nobody is named; no file is read.

mod name;
mod song;

pub use name::key;
use std::collections::HashSet;

/// The names on the list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Names(HashSet<String>);

impl<S: AsRef<str>> FromIterator<S> for Names {
    fn from_iter<I: IntoIterator<Item = S>>(names: I) -> Names {
        Names(names.into_iter().map(|name| key(name.as_ref())).filter(|name| !name.is_empty()).collect())
    }
}

impl Names {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether the list holds a name that `before` did not: only then can a song that was allowed be banned now.
    pub fn adds_to(&self, before: &Names) -> bool {
        self.0.iter().any(|name| !before.0.contains(name))
    }

    /// Whether `name`, as a whole, is on the list.
    pub fn named(&self, name: &str) -> bool {
        !self.0.is_empty() && self.0.contains(&key(name))
    }

    /// Whether the song is by somebody on the list, as its artist or as a guest it states. `parts` is asked only
    /// when a name of the list stands inside the credit, to learn whether the credit is made of several artists
    /// ("A & B"); what it answers is names too.
    pub fn bans(&self, credit: &str, title: &str, parts: impl FnOnce(&str) -> Vec<String>) -> bool {
        if self.0.is_empty() {
            return false;
        }
        if song::stated(credit, title).iter().any(|name| self.named(name)) {
            return true;
        }
        let inside = key(credit);
        self.0.iter().any(|name| inside.contains(name.as_str())) && parts(credit).iter().any(|name| self.named(name))
    }

    /// Whether the title may state a guest at all; when it cannot, the credit alone decides and can be remembered.
    pub fn title_matters(title: &str) -> bool {
        song::has_guest_word(title)
    }
}
