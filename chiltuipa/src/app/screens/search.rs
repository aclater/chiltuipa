//! The page of a search: what the plugins and native sources found, kept
//! under what the library found.
//!
//! Invariants: only the "Sources" heading and the rows under it are replaced
//! when results arrive; the library's rows above are never touched, and
//! nothing is done unless the current page is a search.

use super::super::{App, Item, Page, Rows};
use chilpa_api::navigation::Screen;

impl App {
    /// What the plugins found, under what the library did.
    pub(in crate::app) fn show_hits(&mut self) {
        if self.tabs.current().screen != Screen::Search {
            return;
        }
        // A native source's results are the rows Chilpa's window reads; the
        // older kinds (radio, worker and wasm plugins) are the hits.
        let native: Vec<Item> = self.api.source_found_rows("all").into_iter().filter_map(|row| {
            let chilpa_api::FoundRow::Remote(r) = &row else { return None };
            if r.item.is_none() || !matches!(r.entity.as_str(), "track" | "album" | "playlist") {
                return None;
            }
            let kind = match r.entity.as_str() { "album" => "Album", "playlist" => "Playlist", _ => "" };
            let detail = [kind, r.detail.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
            let (title, playable, source, id, icon) = (r.title.clone(), !r.no_audio, r.name.clone(), r.source.clone(), row.source_icon());
            Some(Item::Source { title, detail, source, id, icon, playable, row })
        }).collect();
        let natives: Vec<&str> = native.iter().filter_map(|i| match i { Item::Source { row: chilpa_api::FoundRow::Remote(r), .. } => Some(r.source.as_str()), _ => None }).collect();
        self.know_sources();
        // A source that has no native rows is known by its panel's picture.
        let panels: Vec<(String, String)> = self.api.source_panels().into_iter().map(|p| (p.id, p.icon_image)).collect();
        let mut hits: Vec<Item> = self.api.found().iter().enumerate().filter(|(_, hit)| hit.source != "local" && !natives.contains(&hit.source.as_str()))
            .map(|(at, hit)| Item::Hit { at, title: hit.title.clone(), detail: hit.artist.clone(), source: hit.source_name.clone(), id: hit.source.clone(), icon: panels.iter().find(|(id, _)| *id == hit.source).map(|(_, icon)| icon.clone()).unwrap_or_default(), playable: hit.playable })
            .collect();
        hits.extend(native);
        if let Some(Page { rows: Rows::Mixed(items), .. }) = self.pages.get_mut(&self.tabs.visit()) {
            items.retain(|item| !matches!(item, Item::Hit { .. } | Item::Source { .. }) && !matches!(item, Item::Heading(name) if name == "Sources"));
            if !hits.is_empty() {
                items.push(Item::Heading("Sources".into()));
                items.extend(hits);
            }
        }
    }
}
