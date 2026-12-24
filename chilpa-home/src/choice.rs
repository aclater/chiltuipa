//! Which sections the home page has, in which order, how many rows each shows
//! and how it is drawn. The choice is the one Chilpa's own Home keeps under
//! the preference `ui.home.sections` (a JSON list of `{id, enabled, size,
//! mode}`), read and written in the same form, so that desktop Chilpa and a
//! terminal frontend on one profile agree.
//!
//! Source shelves (what a plugin offers on Home) are not here: see the README.

use serde_json::{json, Value};

/// The preference Chilpa keeps the choice in.
pub const PREFERENCE: &str = "ui.home.sections";

/// What a section holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Albums,
    Tracks,
    Playlists,
}

/// What Chilpa's Home can show of its own, with the names it asks `chilpa-api` by.
#[derive(Debug, PartialEq, Eq)]
pub struct Spec {
    /// The id the choice names it by.
    pub id: &'static str,
    /// The English text; the caller passes it through `chilpa_i18n::t`. These
    /// are msgids Chilpa's catalogs already hold.
    pub title: &'static str,
    pub kind: Kind,
    /// The kind `Chilpa::home_section` takes ("recentlyPlayed", "recentlyPlayedEverywhere",
    /// "recentlyAdded", "mostPlayed"); empty for playlists, which have their own call.
    pub source: &'static str,
    /// Playlists only: from every source, or the library's own.
    pub all_sources: bool,
    /// Chilpa draws it as a compact grid until "cards" is chosen.
    pub compact: bool,
}

/// In the order a new profile shows them.
pub const AVAILABLE: [Spec; 6] = [
    Spec { id: "library.recentlyPlayed", title: "Recently played albums in the library", kind: Kind::Albums, source: "recentlyPlayed", all_sources: false, compact: true },
    Spec { id: "everywhere.recentlyPlayed", title: "Recently played albums", kind: Kind::Albums, source: "recentlyPlayedEverywhere", all_sources: false, compact: true },
    Spec { id: "library.recentPlaylists", title: "Recently played playlists in the library", kind: Kind::Playlists, source: "", all_sources: false, compact: false },
    Spec { id: "everywhere.recentPlaylists", title: "Recently played playlists", kind: Kind::Playlists, source: "", all_sources: true, compact: false },
    Spec { id: "library.recentlyAdded", title: "Recently added albums", kind: Kind::Albums, source: "recentlyAdded", all_sources: false, compact: false },
    Spec { id: "library.mostPlayed", title: "Most played tracks", kind: Kind::Tracks, source: "mostPlayed", all_sources: false, compact: true },
];

/// One entry of the kept choice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub id: String,
    pub enabled: bool,
    /// How many rows; 0 is the caller's default.
    pub size: usize,
    /// "cards" for cards; empty for the section's own drawing.
    pub mode: String,
}

/// A section as the page has it: what it is and what was chosen for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub spec: &'static Spec,
    pub enabled: bool,
    pub size: usize,
    pub cards: bool,
}

/// What to ask `chilpa-api` for a section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    /// `Chilpa::home_section(kind, limit, ...)` giving albums.
    Albums { kind: &'static str, limit: usize },
    /// `Chilpa::home_section("mostPlayed", limit, ...)`.
    Tracks { limit: usize },
    /// `Chilpa::recently_listened_playlists(all_sources, limit)`.
    Playlists { all_sources: bool, limit: usize },
}

impl Section {
    /// Rows to ask for: the size chosen, or `default` when none was.
    pub fn limit(&self, default: usize) -> usize {
        if self.size > 0 { self.size } else { default.max(1) }
    }

    pub fn request(&self, default: usize) -> Request {
        let limit = self.limit(default);
        match self.spec.kind {
            Kind::Albums => Request::Albums { kind: self.spec.source, limit },
            Kind::Tracks => Request::Tracks { limit },
            Kind::Playlists => Request::Playlists { all_sources: self.spec.all_sources, limit },
        }
    }

    /// A compact grid: what Chilpa draws for a section that can be one, until cards are chosen.
    pub fn grid(&self) -> bool {
        self.spec.compact && !self.cards
    }
}

/// The kept choice, read. Whatever is not a list of entries with an id gives
/// no choices; an entry that is not understood is left out, as Chilpa does.
pub fn parse(text: &str) -> Vec<Choice> {
    let Ok(Value::Array(rows)) = serde_json::from_str::<Value>(text) else { return Vec::new() };
    rows.iter().filter_map(|row| {
        let id = row.get("id")?.as_str()?.to_string();
        Some(Choice {
            id,
            enabled: row.get("enabled").and_then(Value::as_bool).unwrap_or(true),
            size: row.get("size").and_then(Value::as_u64).map_or(0, |n| usize::try_from(n).unwrap_or(0)),
            mode: row.get("mode").and_then(Value::as_str).unwrap_or("").to_string(),
        })
    }).collect()
}

/// The choice as Chilpa writes it.
pub fn encode(choices: &[Choice]) -> String {
    Value::Array(choices.iter().map(|c| json!({"id": c.id, "enabled": c.enabled, "size": c.size, "mode": c.mode})).collect()).to_string()
}

/// The sections in the order chosen: what the choice names first, in its
/// order, once each, then what it does not name, in the default order, shown.
/// An id the choice names and Chilpa does not offer (a source shelf, a section
/// of a later Chilpa) is left out and is not lost: see [`choices`].
pub fn order(kept: &[Choice]) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    let mut add = |spec: &'static Spec, choice: Option<&Choice>| {
        if sections.iter().any(|s| s.spec.id == spec.id) {
            return;
        }
        sections.push(Section {
            spec,
            enabled: choice.is_none_or(|c| c.enabled),
            size: choice.map_or(0, |c| c.size),
            cards: choice.is_some_and(|c| c.mode == "cards"),
        });
    };
    for choice in kept {
        if let Some(spec) = AVAILABLE.iter().find(|s| s.id == choice.id) {
            add(spec, Some(choice));
        }
    }
    for spec in &AVAILABLE {
        add(spec, None);
    }
    sections
}

/// The sections as a choice to keep. `kept` is the choice as it was read:
/// entries it holds for ids this crate does not know come after, unchanged,
/// so that a source shelf chosen in desktop Chilpa survives a change here.
pub fn choices(sections: &[Section], kept: &[Choice]) -> Vec<Choice> {
    let mut out: Vec<Choice> = sections.iter().map(|s| Choice {
        id: s.spec.id.to_string(), enabled: s.enabled, size: s.size, mode: if s.cards { "cards".into() } else { String::new() },
    }).collect();
    out.extend(kept.iter().filter(|c| !AVAILABLE.iter().any(|s| s.id == c.id)).cloned());
    out
}

/// Moves a section up (`-1`) or down (`1`); nothing happens past either end.
pub fn move_section(sections: &mut [Section], index: usize, delta: isize) {
    let Some(other) = index.checked_add_signed(delta).filter(|o| *o < sections.len() && index < sections.len()) else { return };
    sections.swap(index, other);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(sections: &[Section]) -> Vec<&'static str> {
        sections.iter().map(|s| s.spec.id).collect()
    }

    fn choice(id: &str, enabled: bool, size: usize, mode: &str) -> Choice {
        Choice { id: id.into(), enabled, size, mode: mode.into() }
    }

    #[test]
    fn a_new_profile_has_all_six_in_default_order_shown() {
        let sections = order(&[]);
        assert_eq!(ids(&sections), AVAILABLE.map(|s| s.id));
        assert!(sections.iter().all(|s| s.enabled && s.size == 0 && !s.cards));
    }

    #[test]
    fn order_table() {
        let all = AVAILABLE.map(|s| s.id);
        let table: Vec<(Vec<Choice>, Vec<&str>)> = vec![
            (vec![choice("library.mostPlayed", true, 0, "")], vec!["library.mostPlayed", all[0], all[1], all[2], all[3], all[4]]),
            (vec![choice("library.recentlyAdded", false, 0, ""), choice("library.recentlyAdded", true, 5, "")], vec!["library.recentlyAdded", all[0], all[1], all[2], all[3], all[5]]),
            (vec![choice("source:x:shelf", true, 0, ""), choice("nonsense", true, 0, "")], all.to_vec()),
        ];
        for (kept, want) in table {
            assert_eq!(ids(&order(&kept)), want, "{kept:?}");
        }
        let sections = order(&[choice("library.recentlyAdded", false, 5, "cards"), choice("library.recentlyAdded", true, 9, "")]);
        assert!(!sections[0].enabled && sections[0].size == 5 && sections[0].cards, "the first entry for an id counts");
    }

    #[test]
    fn requests_name_what_chilpa_api_takes() {
        let sections = order(&[choice("everywhere.recentPlaylists", true, 7, ""), choice("library.mostPlayed", true, 0, "cards")]);
        assert_eq!(sections[0].request(12), Request::Playlists { all_sources: true, limit: 7 });
        assert_eq!(sections[1].request(12), Request::Tracks { limit: 12 });
        assert_eq!(sections[2].request(12), Request::Albums { kind: "recentlyPlayed", limit: 12 });
        assert_eq!(sections[3].request(0), Request::Albums { kind: "recentlyPlayedEverywhere", limit: 1 });
        assert!(sections[1].spec.compact && !sections[1].grid(), "cards turn a compact grid off");
        assert!(sections[2].grid());
        let added = sections.iter().find(|s| s.spec.id == "library.recentlyAdded").unwrap();
        assert!(!added.grid(), "recently added is a shelf of cards from the start");
    }

    #[test]
    fn parse_reads_what_chilpa_writes_and_nothing_else() {
        let text = r#"[{"id":"library.recentlyAdded","enabled":false,"size":6,"mode":"cards"},{"id":"library.mostPlayed"},{"enabled":true},{"id":3},"x"]"#;
        assert_eq!(parse(text), vec![choice("library.recentlyAdded", false, 6, "cards"), choice("library.mostPlayed", true, 0, "")]);
        for bad in ["", "[]", "{}", "null", "[1,2", "\"a\"", "{\"id\":\"library.mostPlayed\"}"] {
            assert!(parse(bad).is_empty(), "{bad}");
        }
        assert_eq!(parse(r#"[{"id":"a","size":-1},{"id":"b","size":1.5},{"id":"c","size":"4"}]"#).iter().map(|c| c.size).collect::<Vec<_>>(), [0, 0, 0]);
    }

    #[test]
    fn encode_round_trips_and_has_the_keys_chilpa_writes() {
        let kept = vec![choice("library.mostPlayed", true, 4, ""), choice("library.recentlyAdded", false, 0, "cards")];
        assert_eq!(parse(&encode(&kept)), kept);
        assert_eq!(encode(&kept[..1]), r#"[{"enabled":true,"id":"library.mostPlayed","mode":"","size":4}]"#);
    }

    #[test]
    fn a_change_keeps_what_this_crate_does_not_know() {
        let kept = parse(r#"[{"id":"source:fx:choice","enabled":true,"size":3,"mode":""},{"id":"library.mostPlayed","enabled":true,"size":0,"mode":""}]"#);
        let mut sections = order(&kept);
        move_section(&mut sections, 0, 1);
        let out = choices(&sections, &kept);
        assert_eq!(out.len(), 7);
        assert_eq!(out.last().unwrap().id, "source:fx:choice");
        assert_eq!(out[1].id, "library.mostPlayed");
        // What was written is read back to the same order.
        assert_eq!(ids(&order(&out)), ids(&sections));
    }

    #[test]
    fn moving_stops_at_the_ends() {
        let mut sections = order(&[]);
        let before = ids(&sections);
        move_section(&mut sections, 0, -1);
        move_section(&mut sections, 5, 1);
        move_section(&mut sections, 9, -1);
        assert_eq!(ids(&sections), before);
        move_section(&mut sections, 2, -1);
        assert_eq!(ids(&sections)[1], before[2]);
    }
}
