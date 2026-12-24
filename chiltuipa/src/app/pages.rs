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
            Screen::Artists => self.ask(visit, |reader| Rows::Artists(reader.artists("album"))),
            Screen::Tracks => self.ask(visit, move |reader| Rows::Tracks(reader.snapshot(&filter, chilpa_api::TrackOrder::Title).ids)),
            Screen::Artist => {
                let albums = self.api.artist_albums(&at.key);
                self.fill(visit, Rows::Albums(albums.iter().map(|a| a.id).collect()));
            }
            Screen::Album => {
                let items = self.album_items(at.id, &at.key);
                self.fill(visit, Rows::Mixed(items));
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
        // One entry for each record, however many folders hold it.
        let rows = match rows {
            Rows::Albums(ids) if ids.len() > 1 => {
                // In chunks, as the library asks for a few hundred at a time.
                let albums = crate::copies::read_in_chunks(&ids, |chunk| self.api.albums_by_ids(chunk));
                // A compilation the server made one album for each artist of is one entry.
                let groups = self.torn_groups(&albums);
                let (listed, various) = crate::copies::join_compilations(&ids, &groups, &albums);
                let (kept, counts) = crate::copies::join_ids(&listed, &albums);
                // What this read says replaces what an earlier one said of these ids.
                let these: std::collections::HashSet<i64> = ids.iter().copied().collect();
                self.joined.retain(|id, _| !these.contains(id));
                self.joined.extend(counts);
                self.various.retain(|id, _| !these.contains(id));
                self.various.extend(various);
                Rows::Albums(kept)
            }
            // A search shows a compilation as one album too.
            Rows::Mixed(items) if items.iter().filter(|i| matches!(i, Item::Album(_))).count() > 2 => {
                let found: Vec<chilpa_api::Album> = items.iter().filter_map(|i| if let Item::Album(a) = i { Some(a.clone()) } else { None }).collect();
                let groups = self.torn_groups(&found);
                let mut joined = crate::copies::join_albums(found, &groups).into_iter();
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    match item {
                        Item::Album(_) => out.extend(joined.next().map(Item::Album)),
                        other => out.push(other),
                    }
                }
                Rows::Mixed(out)
            }
            other => other,
        };
        let Some(page) = self.pages.get_mut(&visit) else { return };
        page.rows = rows;
        page.albums.clear();
        page.tracks.clear();
        page.cursor = page.cursor.min(page.rows.len().saturating_sub(1));
        page.settle(1);
    }

    /// The library changed underneath: every page is read again, in place.
    pub(super) fn reload(&mut self) {
        self.every_album = None;
        self.torn = None;
        self.marks = None;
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
                if let Some(songs) = self.various.get(id) {
                    album.artist = crate::copies::VARIOUS_ARTISTS.to_string();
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
                return (album.artwork_path, album.title, album.artist);
            }
        }
        let cursor = self.page().cursor;
        match self.item(cursor) {
            Some(Item::Album(album)) => (album.artwork_path, album.title, album.artist),
            Some(Item::Artist(artist)) => (artist.artwork_path, artist.name, String::new()),
            Some(Item::Track { row, .. }) => (row.artwork_path, row.album, row.artist),
            _ => Default::default(),
        }
    }

    pub fn favorite(&mut self, id: i64) -> bool {
        if self.marks.is_none() {
            self.marks = self.api.marks();
        }
        self.marks.as_ref().is_some_and(|marks| marks.favorite("track", &id.to_string()))
    }

    pub(super) fn read_queue(&mut self) {
        let (rows, keys) = self.api.listen_rows(self.api.listen_selected(), "", true);
        let items: Vec<Item> = rows.into_iter().zip(keys).map(|(entry, key)| item(entry, key)).collect();
        let playing = self.api.listen_playing_key();
        let first = self.queue.is_none();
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

