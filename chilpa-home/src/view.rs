//! How a page is drawn, remembered for each page, and which page opens first.
//! These are the terminal frontend's own choices, not Chilpa's (Chilpa's Home
//! has cards and a compact grid per section: see [`crate::Section`]); the
//! text form is a line of `key = value` as chiltuipa's own settings are.

use std::collections::BTreeMap;

/// Covers in a grid, covers with text in columns, or plain compact lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Grid,
    Columns,
    Lines,
}

impl View {
    pub const ALL: [View; 3] = [View::Grid, View::Columns, View::Lines];

    pub fn name(self) -> &'static str {
        match self {
            View::Grid => "grid",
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
            View::Grid => View::Columns,
            View::Columns => View::Lines,
            View::Lines => View::Grid,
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
            Some((page.to_string(), View::parse(value)?)).filter(|_| ok)
        }).collect();
        Views { pages }
    }
}

/// Which page opens first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Start {
    #[default]
    Home,
    Albums,
    /// The page that was open when the program was left.
    Left,
}

impl Start {
    pub fn name(self) -> &'static str {
        match self {
            Start::Home => "home",
            Start::Albums => "albums",
            Start::Left => "left",
        }
    }

    pub fn parse(text: &str) -> Option<Start> {
        [Start::Home, Start::Albums, Start::Left].into_iter().find(|s| s.name() == text.trim().to_ascii_lowercase())
    }

    /// The page to open: the one left when that is chosen and there is one.
    pub fn page<'a>(self, left: Option<&'a str>) -> &'a str {
        match self {
            Start::Home => "home",
            Start::Albums => "albums",
            Start::Left => left.filter(|p| !p.is_empty()).unwrap_or("home"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_key_cycles_the_three_views() {
        let mut v = View::default();
        let seen: Vec<View> = (0..4).map(|_| { v = v.next(); v }).collect();
        assert_eq!(seen, [View::Columns, View::Lines, View::Grid, View::Columns]);
    }

    #[test]
    fn views_are_remembered_for_each_page() {
        let mut views = Views::default();
        assert_eq!(views.of("home"), View::Grid);
        assert_eq!(views.switch("albums"), View::Columns);
        assert_eq!(views.switch("albums"), View::Lines);
        assert_eq!(views.of("home"), View::Grid, "another page is not changed");
        assert_eq!(Views::decode(&views.encode()), views);
        assert_eq!(views.encode(), "view.albums = lines\n");
    }

    #[test]
    fn decode_skips_what_it_does_not_understand() {
        let text = "view.home = Columns\nview.artists = sideways\nfoo = grid\nview. = grid\nview.a b = grid\nno equals\nview.playlists = lines\n";
        let views = Views::decode(text);
        assert_eq!((views.of("home"), views.of("artists"), views.of("playlists")), (View::Columns, View::Grid, View::Lines));
        assert_eq!(views.encode(), "view.home = columns\nview.playlists = lines\n");
        assert_eq!(Views::decode(""), Views::default());
    }

    #[test]
    fn the_first_page() {
        for (start, left, want) in [
            (Start::Home, Some("queue"), "home"), (Start::Albums, None, "albums"), (Start::Left, Some("artists"), "artists"),
            (Start::Left, None, "home"), (Start::Left, Some(""), "home"),
        ] {
            assert_eq!(start.page(left), want);
        }
        assert_eq!(Start::parse(" Left "), Some(Start::Left));
        assert_eq!(Start::parse("last"), None);
    }
}
