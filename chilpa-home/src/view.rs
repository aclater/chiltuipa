//! How a page is drawn, remembered for each page.
//! These are the terminal frontend's own choices, not Chilpa's (Chilpa's Home
//! has cards and a compact grid per section: see [`crate::Section`]); the
//! text form is a line of `key = value` as chiltuipa's own settings are.

use std::collections::BTreeMap;

/// Covers on shelves, covers with text in columns, or plain compact lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Shelves,
    Columns,
    Lines,
}

impl View {
    pub const ALL: [View; 3] = [View::Shelves, View::Columns, View::Lines];

    pub fn name(self) -> &'static str {
        match self {
            View::Shelves => "shelves",
            View::Columns => "columns",
            View::Lines => "lines",
        }
    }

    pub fn parse(text: &str) -> Option<View> {
        View::ALL.into_iter().find(|v| v.name() == text.trim().to_ascii_lowercase())
    }

    /// The view one key press switches to.
    pub fn next(self) -> View {
        match self {
            View::Shelves => View::Columns,
            View::Columns => View::Lines,
            View::Lines => View::Shelves,
        }
    }
}

/// The view chosen for each page ("home", "albums", "artists", "playlists").
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Views {
    pages: BTreeMap<String, View>,
}

impl Views {
    /// The view of a page, the default when none was chosen.
    pub fn of(&self, page: &str) -> View {
        self.pages.get(page).copied().unwrap_or_default()
    }

    /// Switches a page to its next view and says which.
    pub fn switch(&mut self, page: &str) -> View {
        let next = self.of(page).next();
        self.pages.insert(page.to_string(), next);
        next
    }

    /// One `view.<page> = <view>` line each, in page order.
    pub fn encode(&self) -> String {
        self.pages.iter().map(|(page, view)| format!("view.{page} = {}\n", view.name())).collect()
    }

    /// What `encode` wrote; a line that is not one is skipped, so a file from
    /// a later version or by hand does not stop the rest.
    pub fn decode(text: &str) -> Views {
        let pages = text.lines().filter_map(|line| {
            let (key, value) = line.split_once('=')?;
            let page = key.trim().strip_prefix("view.")?.trim();
            let ok = !page.is_empty() && page.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
            ok.then_some((page.to_string(), View::parse(value)?))
        }).collect();
        Views { pages }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_key_cycles_the_three_views() {
        let mut v = View::default();
        let seen: Vec<View> = (0..4).map(|_| { v = v.next(); v }).collect();
        assert_eq!(seen, [View::Columns, View::Lines, View::Shelves, View::Columns]);
    }

    #[test]
    fn views_are_remembered_for_each_page() {
        let mut views = Views::default();
        assert_eq!(views.of("home"), View::Shelves);
        assert_eq!(views.switch("albums"), View::Columns);
        assert_eq!(views.switch("albums"), View::Lines);
        assert_eq!(views.of("home"), View::Shelves, "another page is not changed");
        assert_eq!(Views::decode(&views.encode()), views);
        assert_eq!(views.encode(), "view.albums = lines\n");
    }

    #[test]
    fn decode_skips_what_it_does_not_understand() {
        let text = "view.home = Columns\nview.artists = sideways\nfoo = shelves\nview. = shelves\nview.a b = shelves\nno equals\nview.playlists = lines\n";
        let views = Views::decode(text);
        assert_eq!((views.of("home"), views.of("artists"), views.of("playlists")), (View::Columns, View::Shelves, View::Lines));
        assert_eq!(views.encode(), "view.home = columns\nview.playlists = lines\n");
        assert_eq!(Views::decode(""), Views::default());
    }
}
