//! The page of a record or playlist that a source found. Chilpa takes the record into its catalog at
//! once, but asks the source for the songs afterwards; the page says that it waits, shows the songs when
//! they come, and says in words when the source failed or has none.
//!
//! Invariants: only the page (visit) that asked is filled, so a listener who has gone elsewhere is not
//! disturbed; a page waits only while Chilpa itself says that it is still reading; the cursor ends on
//! the first song.

use super::{App, Item, Rows};

impl App {
    /// Reads the page of the source record `id` for `visit`: its songs, or what is the matter.
    pub(super) fn read_source_album(&mut self, visit: u64, id: i64) {
        self.source_waits.retain(|wait| *wait != (visit, id));
        let items = self.album_items(id, "");
        if items.iter().any(|item| matches!(item, Item::Track { .. })) {
            return self.fill(visit, Rows::Mixed(items));
        }
        let (said, over) = self.source_words(id);
        if !over {
            self.source_waits.push((visit, id));
        }
        self.fill(visit, Rows::Failed(said));
    }

    /// What to say of a record whose songs are not there: and whether that is final.
    fn source_words(&mut self, id: i64) -> (String, bool) {
        let Some(page) = self.api.cached_album_page_with_credits(id, false) else {
            return ("That record is not in the catalog any more".to_string(), true);
        };
        let name = page.versions.first().map(|v| v.source.label.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| "The source".to_string());
        let info = page.heading.info;
        if info.is_empty() {
            return (format!("{name} has no songs on this record"), true);
        }
        if info == chilpa_i18n::t_args("Reading it from {}…", &[&name]) {
            return (format!("Reading the songs from {name}…"), false);
        }
        (format!("{name} could not give the songs: {info}"), true)
    }

    /// Fills the pages that wait for a source. True when one of them changed.
    pub(super) fn source_albums_tick(&mut self) -> bool {
        let waits = std::mem::take(&mut self.source_waits);
        let mut changed = false;
        for (visit, id) in waits {
            if !self.pages.contains_key(&visit) {
                continue;
            }
            self.read_source_album(visit, id);
            changed |= !self.source_waits.contains(&(visit, id));
        }
        changed
    }
}
