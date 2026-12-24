//! A record's page: its editions (copies of the same record that Chilpa
//! keeps apart or that share a folder), and the rows of the page.
//!
//! Invariants: editions are listed best first; a record with one edition
//! lists its tracks, with several a line each; the key `ed:record:part`
//! names one edition and opens only that.

use super::super::pages::item;
use super::super::{App, Item, WHOLE_DISC};
use crate::editions::{self, Song};
use chilpa_api::format::clock;
use chilpa_api::Filter;

impl App {
    /// Every edition of a record, best first: those Chilpa keeps apart, and
    /// those that share a folder. Each is (record id, part, rows).
    pub(in crate::app) fn editions_of(&mut self, album: i64) -> Vec<(i64, usize, Vec<chilpa_api::TrackRow>)> {
        let mut ids = vec![album];
        self.more_folders = 0;
        if album > 0 {
            if let Some(page) = self.api.reader().and_then(|reader| reader.album_page_with_credits(album, false, false)) {
                let versions: Vec<i64> = page.versions.iter().map(|v| v.id).collect();
                if !versions.is_empty() {
                    ids = versions;
                }
            }
        }
        // The rows of the same record in other folders: same artist and title.
        if let Some(this) = self.api.album(album).filter(|_| album > 0) {
            let key = crate::copies::key(&this.artist, &this.title);
            if !key.is_empty() {
                // By the same name as the list joins by, whatever the spelling of the artist.
                // Read once and kept until the library changes.
                if self.every_album.is_none() {
                    let order = self.api.album_order();
                    let every = self.api.reader().map(|reader| reader.albums_view(&order, "", "", &Filter::default()).ids).unwrap_or_default();
                    self.every_album = Some(crate::copies::read_in_chunks(&every, |chunk| self.api.albums_by_ids(chunk)));
                }
                let albums = self.every_album.as_deref().unwrap_or_default();
                let (all, dropped) = crate::copies::siblings(ids, crate::copies::same_record(albums, &key));
                (ids, self.more_folders) = (all, dropped);
            }
        }
        // A compilation the server tore into one album for each artist: its parts are one record,
        // and all its songs are one list in the order of the record.
        if album > 0 {
            if let Some(rows) = self.compilation_rows(album) {
                let first = self.parts_of(album).first().copied().unwrap_or(album);
                let songs: Vec<Song> = rows.iter().map(Song::of).collect();
                return editions::split(&songs).into_iter().enumerate().map(|(part, members)| (first, part, members.into_iter().map(|at| rows[at].clone()).collect())).collect();
            }
        }
        let mut found = Vec::new();
        for id in ids {
            let mut rows = self.api.album_track_rows(id);
            // The file that holds the whole disc is the disc again: not played after it, but a line of its own.
            let lengths: Vec<u64> = rows.iter().map(|row| row.duration_ms).collect();
            let whole_file = crate::copies::whole_disc_file(&lengths).map(|at| rows.remove(at));
            if rows.is_empty() {
                continue;
            }
            let songs: Vec<Song> = rows.iter().map(Song::of).collect();
            for (part, members) in editions::split(&songs).into_iter().enumerate() {
                found.push((id, part, members.into_iter().map(|at| rows[at].clone()).collect()));
            }
            // Left out of the copy, but not lost: a line of its own that plays it.
            if let Some(row) = whole_file {
                found.push((id, WHOLE_DISC, vec![row]));
            }
        }
        found
    }

    /// The parts of the compilation that holds `album`, or none. The library is read once.
    pub(in crate::app) fn parts_of(&mut self, album: i64) -> Vec<i64> {
        if self.torn.is_none() {
            if self.every_album.is_none() {
                let order = self.api.album_order();
                let every = self.api.reader().map(|reader| reader.albums_view(&order, "", "", &Filter::default()).ids).unwrap_or_default();
                self.every_album = Some(crate::copies::read_in_chunks(&every, |chunk| self.api.albums_by_ids(chunk)));
            }
            let every = self.every_album.take().unwrap_or_default();
            self.torn = Some(crate::copies::compilation_parts(&every, |id| self.api.album_track_rows(id)));
            self.every_album = Some(every);
        }
        crate::copies::parts_with(self.torn.as_deref().unwrap_or_default(), album)
    }

    /// The songs of all parts of the compilation that holds `album`, in the order of the record.
    fn compilation_rows(&mut self, album: i64) -> Option<Vec<chilpa_api::TrackRow>> {
        let parts = self.parts_of(album);
        if parts.is_empty() {
            return None;
        }
        let mut rows: Vec<chilpa_api::TrackRow> = parts.into_iter().flat_map(|id| self.api.album_track_rows(id)).collect();
        crate::copies::in_record_order(&mut rows);
        Some(rows)
    }

    /// The groups of parts to join among `albums`: those of the library when they were read, else those the albums say.
    pub(in crate::app) fn torn_groups(&mut self, albums: &[chilpa_api::Album]) -> Vec<Vec<i64>> {
        let mut groups = self.torn.clone().unwrap_or_default();
        for group in crate::copies::compilation_parts(albums, |id| self.api.album_track_rows(id)) {
            if !groups.contains(&group) {
                groups.push(group);
            }
        }
        groups
    }

    /// The rows of a record's page: its tracks when it has one edition, a
    /// line for each when it has several, and the tracks of one edition
    /// when the key names it ("ed:record:part").
    pub(in crate::app) fn album_items(&mut self, album: i64, key: &str) -> Vec<Item> {
        let wanted = key.strip_prefix("ed:").and_then(|k| k.split_once(':')).and_then(|(id, part)| Some((id.parse::<i64>().ok()?, part.parse::<usize>().ok()?)));
        let all = self.editions_of(wanted.map_or(album, |(id, _)| id));
        let all: Vec<_> = all.into_iter().filter(|(id, ..)| wanted.is_none_or(|(want, _)| *id == want)).collect();
        let shown = match wanted {
            Some((_, part)) => all.into_iter().find(|(_, p, _)| *p == part).into_iter().collect(),
            None => all,
        };
        if wanted.is_none() && shown.len() > 1 {
            let note = crate::copies::more_note(self.more_folders).map(Item::Heading);
            let lines = shown.iter().map(|(id, part, rows)| {
                let songs: Vec<Song> = rows.iter().map(Song::of).collect();
                let all: Vec<usize> = (0..songs.len()).collect();
                let ms: u64 = rows.iter().map(|row| row.duration_ms).sum();
                let label = if *part == WHOLE_DISC { "whole disc in one file".to_string() } else { editions::label(&songs, &all) };
                Item::Edition { album_id: *id, part: *part, label, detail: clock(ms) }
            }).chain(note).collect();
            return lines;
        }
        let Some((id, _, rows)) = shown.into_iter().next() else { return Vec::new() };
        // The songs of a compilation come from all its parts: in the order of the record, as a list.
        if !self.parts_of(id).is_empty() {
            return rows.into_iter().map(|row| Item::Track { row, key: String::new() }).collect();
        }
        let keep: std::collections::HashSet<String> = rows.iter().map(|row| row.path.clone()).collect();
        let mut items = Vec::new();
        let mut header: Option<Item> = None;
        for entry in self.api.album_track_entries(id) {
            match item(entry, String::new()) {
                Item::Track { row, key } if keep.contains(&row.path) => {
                    items.extend(header.take());
                    items.push(Item::Track { row, key });
                }
                Item::Track { .. } => {}
                heading => header = Some(heading),
            }
        }
        items
    }
}
