//! The pages of the window: which page is open for each visit, how its rows
//! are read (on the facade's query thread, or at once), the cursor's row,
//! the queue page and the cover beside the list.
//!
//! Invariants: a page exists for a visit as soon as it is asked for, and its
//! rows are `Loading` until they arrive; rows come back by visit, so a late
//! answer for a page that was left fills that page and no other; long lists
//! hold ids and read their rows `PAGE` at a time.

use super::{App, Item, Page, Rows, PAGE};
use crate::editions;
use chilpa_api::navigation::{Route, Screen};
use chilpa_api::TrackEntry;

impl App {
    /// The list the cursor is in: the queue while it is open, or the page.
    pub fn page(&mut self) -> &mut Page {
        if let Some(queue) = &mut self.queue {
            return queue;
        }
        self.pages.entry(self.tabs.visit()).or_default()
    }

    /// Reads the page the active tab is on, unless it is there already.
    pub(super) fn load(&mut self) {
        let visit = self.tabs.visit();
        if self.pages.contains_key(&visit) {
            return;
        }
        self.pages.insert(visit, Page::default());
        self.blocked_read();
        self.read_page(visit, self.tabs.current());
    }

    pub(super) fn read_page(&mut self, visit: u64, at: Route) {
        let filter = self.filter.clone();
        match at.screen {
            Screen::Albums | Screen::Library => {
                let order = self.api.album_order();
                // A filter is a query over tracks; its records are what is
                // left of the grid.
                self.ask(visit, move |reader| {
                    if filter.query.is_some() {
                        Rows::Albums(reader.snapshot(&filter, chilpa_api::TrackOrder::Album).album_ids)
                    } else {
                        Rows::Albums(reader.albums_view(&order, "", "", &filter).ids)
                    }
                });
            }
            Screen::Home => self.read_home(visit),
            Screen::Artists => self.ask(visit, |reader| Rows::Artists(reader.artists("album"))),
            Screen::Tracks => self.ask(visit, move |reader| Rows::Tracks(reader.snapshot(&filter, chilpa_api::TrackOrder::Title).ids)),
            Screen::Artist => {
                let albums = self.api.artist_albums(&at.key);
                self.fill(visit, Rows::Albums(albums.iter().map(|a| a.id).collect()));
            }
            Screen::Album if at.id < 0 && at.key.is_empty() => self.read_source_album(visit, at.id),
            Screen::Album => {
                let items = self.album_items(at.id, &at.key);
                self.fill(visit, Rows::Mixed(items));
            }
            Screen::OpenMedia => {
                let rows = self.media_items();
                self.fill(visit, rows);
            }
            Screen::Search => {
                let (target, text) = at.key.split_once(' ').unwrap_or(("all", &at.key));
                let (target, text) = (target.to_string(), text.to_string());
                // Asks the plugins too; what they find arrives with a tick.
                self.api.search_in(&text, 200, &target);
                if target == "all" || target == "local" {
                    self.ask(visit, move |reader| {
                        let found = reader.find(&text, 100);
                        let mut items = Vec::new();
                        let mut part = |name: &str, rows: Vec<Item>| {
                            if !rows.is_empty() {
                                items.push(Item::Heading(name.to_string()));
                                items.extend(rows);
                            }
                        };
                        part("Artists", found.artists.into_iter().map(Item::Artist).collect());
                        part("Albums", crate::copies::collapse(found.albums).into_iter().map(Item::Album).collect());
                        // By record, in the record's order, so that a song which is on
                        // several records says which one each is.
                        if !found.tracks.is_empty() {
                            items.push(Item::Heading("Tracks".to_string()));
                            let mut records: Vec<(i64, Vec<chilpa_api::TrackRow>)> = Vec::new();
                            for row in found.tracks {
                                match records.iter_mut().find(|(id, _)| *id == row.album_id && row.album_id != 0) {
                                    Some((_, rows)) => rows.push(row),
                                    None => records.push((row.album_id, vec![row])),
                                }
                            }
                            for (_, mut rows) in records {
                                rows.sort_by_key(|row| (row.disc, row.number));
                                let first = &rows[0];
                                let by = [first.album.clone(), first.artist.clone(), first.quality.brief(), editions::folder(&first.path)];
                                items.push(Item::Heading(format!("  {}", by.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "))));
                                items.extend(rows.into_iter().map(|row| Item::Track { row, key: String::new() }));
                            }
                        }
                        Rows::Mixed(items)
                    });
                } else {
                    self.fill(visit, Rows::Mixed(Vec::new()));
                }
            }
            Screen::Source if at.key.starts_with("mix:") => self.mix_page(visit, at),
            Screen::PlaylistManager => {
                let items = self.playlist_list_items();
                self.fill(visit, Rows::Mixed(items));
            }
            Screen::SmartPlaylist => self.smart_page(visit, at.id),
            Screen::Playlist => {
                let rows = self.playlist_track_items(at.id);
                self.fill(visit, rows);
            }
            other => self.fill(visit, Rows::Failed(format!("The {} page is not in the console version", other.name()))),
        }
    }

    /// Reads on the facade's query thread; the rows come back with a tick.
    pub(super) fn ask(&mut self, visit: u64, read: impl FnOnce(&chilpa_api::Reader) -> Rows + Send + 'static) {
        if self.worker.is_none() {
            self.worker = self.api.query_worker();
        }
        let tell = self.tell.clone();
        let sent = self.worker.as_ref().is_some_and(|worker| {
            worker.submit_checked(move |reader| {
                let _ = tell.send((visit, match reader {
                    Ok(reader) => read(reader),
                    Err(why) => Rows::Failed(why.to_string()),
                }));
            })
        });
        if !sent {
            self.worker = None;
            let why = self.api.now_playing().error.clone();
            self.fill(visit, Rows::Failed(why));
        }
    }

    pub(super) fn fill(&mut self, visit: u64, rows: Rows) {
        let (rows, various, raw) = self.join_rows(rows);
        let Some(page) = self.pages.get_mut(&visit) else { return };
        page.rows = rows;
        page.various = various;
        page.raw = raw;
        page.albums.clear();
        page.tracks.clear();
        page.cursor = page.cursor.min(page.rows.len().saturating_sub(1));
        page.settle(1);
    }

    /// The library changed underneath: every page is read again, in place.
    pub(super) fn reload(&mut self) {
        self.every_album = None;
        self.torn_old = true;
        self.hunt = None;
        self.marks = None;
        self.mix_forget();
        let active = self.tabs.visit();
        self.pages.retain(|visit, _| *visit == active);
        self.pages.entry(active).or_default();
        self.read_page(active, self.tabs.current());
    }

    /// The row at `at`, read from the library when it is not at hand.
    // A page of rows is only put in once it was read, which an entry cannot say.
    #[allow(clippy::map_entry)]
    pub fn item(&mut self, at: usize) -> Option<Item> {
        let App { api, queue, pages, tabs, .. } = self;
        let page = match queue {
            Some(queue) => queue,
            None => pages.get_mut(&tabs.visit())?,
        };
        match &page.rows {
            Rows::Loading | Rows::Failed(_) => None,
            Rows::Artists(artists) => artists.get(at).cloned().map(Item::Artist),
            Rows::Mixed(items) => items.get(at).cloned(),
            Rows::Albums(ids) => {
                let (slot, from) = (at / PAGE, at / PAGE * PAGE);
                if !page.albums.contains_key(&slot) {
                    let wanted = ids.get(from..(from + PAGE).min(ids.len()))?;
                    page.albums.insert(slot, api.albums_by_ids(wanted));
                }
                let id = ids.get(at)?;
                let mut album = page.albums[&slot].iter().find(|album| album.id == *id).cloned()?;
                if let Some(songs) = page.various.get(id) {
                    album.artist = crate::torn::VARIOUS_ARTISTS.to_string();
                    album.track_count = *songs;
                } else if let Some(rows) = self.joined.get(id) {
                    // Said on the row: the page shows each of them.
                    album.artist = crate::copies::with_count(&album.artist, *rows);
                }
                Some(Item::Album(album))
            }
            Rows::Tracks(ids) => {
                let (slot, from) = (at / PAGE, at / PAGE * PAGE);
                if !page.tracks.contains_key(&slot) {
                    let wanted = ids.get(from..(from + PAGE).min(ids.len()))?;
                    page.tracks.insert(slot, api.track_rows(wanted));
                }
                page.tracks[&slot].get(at - from)?.clone().map(|row| Item::Track { row, key: String::new() })
            }
        }
    }

    pub(super) fn go(&mut self, to: Route) {
        self.leave_page();
        self.queue = None;
        self.tabs.go(to);
        self.load();
    }

    /// The cover beside the list: of the row under the cursor, of the page's
    /// record or artist, or of what plays when the queue is open.
    pub fn beside(&mut self) -> (String, String, String) {
        if self.queue.is_some() || self.lyrics {
            return (self.now.artwork.clone(), self.now.album.clone(), self.now.artist.clone());
        }
        let at = self.tabs.current();
        if at.screen == Screen::Album {
            if let Some(album) = self.api.album(at.id) {
                if at.id < 0 {
                    // A streaming record: the card's own path is stale, the catalog asks for the cover and
                    // has it later. What was shown stays; the cursor's song never stands in for it.
                    let art = self.api.source_album_artwork(at.id, true);
                    let page = self.page();
                    return keep_cover(&mut page.cover, (art, album.title, album.artist));
                }
                return (album.artwork_path, album.title, album.artist);
            }
        }
        let cursor = self.page().cursor;
        match self.item(cursor) {
            // A record of a source: its card's path is stale, the catalog has the cover when it arrives.
            Some(Item::Album(album)) if album.id < 0 => {
                let art = self.api.source_album_artwork(album.id, true);
                (if art.is_empty() { album.artwork_path } else { art }, album.title, album.artist)
            }
            Some(Item::Album(album)) => (album.artwork_path, album.title, album.artist),
            Some(Item::Artist(artist)) => (artist.artwork_path, artist.name, String::new()),
            // A song of a source (in a search or a playlist): the record's cover as the catalog has it now.
            Some(Item::Track { row, .. } | Item::Pick { row, .. }) if row.album_id < 0 => {
                let art = self.api.source_album_artwork(row.album_id, true);
                (if art.is_empty() { row.artwork_path } else { art }, row.album, row.artist)
            }
            Some(Item::Track { row, .. } | Item::Pick { row, .. }) => (row.artwork_path, row.album, row.artist),
            _ => Default::default(),
        }
    }

    pub fn favorite(&mut self, id: i64) -> bool {
        self.marks_now();
        self.marks.as_ref().is_some_and(|marks| marks.favorite("track", &id.to_string()))
    }

    pub(super) fn read_queue(&mut self) {
        let (rows, keys) = self.api.listen_rows(self.api.listen_selected(), "", true);
        let items: Vec<Item> = rows.into_iter().zip(keys).map(|(entry, key)| item(entry, key)).collect();
        let playing = self.api.listen_playing_key();
        let first = self.queue.is_none();
        if first {
            self.leave_page();
        }
        let page = self.queue.get_or_insert_with(Page::default);
        if first {
            page.cursor = items.iter().position(|i| matches!(i, Item::Track { key, .. } if *key == playing)).unwrap_or(0);
        }
        page.cursor = page.cursor.min(items.len().saturating_sub(1));
        page.rows = Rows::Mixed(items);
        page.settle(1);
    }
}

pub(super) fn item(entry: TrackEntry, key: String) -> Item {
    match entry {
        TrackEntry::Header(header) => Item::Heading([header.label, header.meta].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")),
        TrackEntry::Track(row) => Item::Track { row, key },
    }
}


/// The cover of a streaming record's page: a fresh one is kept; none yet (or one the source took away
/// for a moment) leaves the last one that was shown. The title and artist always follow the card.
pub(super) fn keep_cover(kept: &mut Option<(String, String, String)>, fresh: (String, String, String)) -> (String, String, String) {
    let (art, title, artist) = fresh;
    let art = if art.is_empty() { kept.as_ref().map(|k| k.0.clone()).unwrap_or_default() } else { art };
    *kept = (!art.is_empty()).then(|| (art.clone(), title.clone(), artist.clone()));
    (art, title, artist)
}

#[cfg(test)]
mod cover_tests {
    use super::keep_cover;

    fn card(art: &str) -> (String, String, String) {
        (art.into(), "Record".into(), "Band".into())
    }

    #[test]
    fn a_cover_that_was_shown_stays_when_the_card_has_none_again() {
        let mut kept = None;
        assert_eq!(keep_cover(&mut kept, card("/c/a.jpg")).0, "/c/a.jpg");
        assert_eq!(keep_cover(&mut kept, card("")).0, "/c/a.jpg", "the cover went away");
        assert_eq!(keep_cover(&mut kept, card("")).0, "/c/a.jpg", "the cover went away at the next look");
    }

    #[test]
    fn a_late_cover_appears_and_a_new_one_replaces_the_old() {
        let mut kept = None;
        assert_eq!(keep_cover(&mut kept, card("")).0, "");
        assert_eq!(keep_cover(&mut kept, card("/c/a.jpg")).0, "/c/a.jpg");
        assert_eq!(keep_cover(&mut kept, card("/c/b.jpg")).0, "/c/b.jpg");
    }
}
