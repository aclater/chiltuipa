//! A compilation a server tore into one album for each artist, as one entry.
//!
//! One rule for the list, a search, the page, play and queue: the groups are
//! those of the whole library (read once, until it changes, with a limit on the
//! songs read), and a list shows a group as one entry only when every part of
//! it is on that list. The entry then opens as "comp" and the page, play and
//! queue follow that entry; anywhere else the parts are albums as before.

use super::{App, Item, Rows};
use chilpa_api::{Album, Filter, TrackRow};
use std::collections::{HashMap, HashSet};

impl App {
    /// Every album of the library, read once and kept until the library changes.
    pub(super) fn every(&mut self) -> &[Album] {
        if self.every_album.is_none() {
            let order = self.api.album_order();
            let ids = self.api.reader().map(|reader| reader.albums_view(&order, "", "", &Filter::default()).ids).unwrap_or_default();
            self.every_album = Some(crate::copies::read_in_chunks(&ids, |chunk| self.api.albums_by_ids(chunk)));
        }
        self.every_album.as_deref().unwrap_or_default()
    }

    /// The compilations of the library as lists of part ids, found once.
    fn groups(&mut self) -> &[Vec<i64>] {
        if self.torn.is_none() {
            let every = self.every().to_vec();
            self.torn = Some(crate::copies::compilation_parts(&every, |id| self.api.album_track_rows(id), crate::copies::MOST_READS));
        }
        self.torn.as_deref().unwrap_or_default()
    }

    /// The groups whose every part is among `ids`.
    fn groups_within(&mut self, ids: &[i64]) -> Vec<Vec<i64>> {
        let present: HashSet<i64> = ids.iter().copied().collect();
        crate::copies::whole_groups(self.groups(), &present)
    }

    /// The rows of a list as the listener sees them: one entry for each record, however many
    /// folders hold it, and one for each compilation of which the list has every part. Says
    /// which entries are compilations, with their song count.
    pub(super) fn join_rows(&mut self, rows: Rows) -> (Rows, HashMap<i64, usize>) {
        match rows {
            Rows::Albums(ids) if ids.len() > 1 => {
                // In chunks, as the library asks for a few hundred at a time.
                let albums = crate::copies::read_in_chunks(&ids, |chunk| self.api.albums_by_ids(chunk));
                let groups = self.groups_within(&ids);
                let (listed, various) = crate::copies::join_compilations(&ids, &groups, &albums);
                let (kept, counts) = crate::copies::join_ids(&listed, &albums);
                // What this read says replaces what an earlier one said of these ids.
                let these: HashSet<i64> = ids.iter().copied().collect();
                self.joined.retain(|id, _| !these.contains(id));
                self.joined.extend(counts);
                (Rows::Albums(kept), various)
            }
            // A search: its albums are one run of rows, built once and put back in its place.
            Rows::Mixed(mut items) if items.iter().filter(|i| matches!(i, Item::Album(_))).count() > 2 => {
                let first = items.iter().position(|i| matches!(i, Item::Album(_))).unwrap_or(0);
                let found: Vec<Album> = items.iter().filter_map(|i| if let Item::Album(a) = i { Some(a.clone()) } else { None }).collect();
                let ids: Vec<i64> = found.iter().map(|a| a.id).collect();
                let groups = self.groups_within(&ids);
                let (albums, various) = crate::copies::join_albums(found, &groups);
                items.retain(|i| !matches!(i, Item::Album(_)));
                items.splice(first..first, albums.into_iter().map(Item::Album));
                (Rows::Mixed(items), various)
            }
            other => (other, HashMap::new()),
        }
    }

    /// The songs of the compilation whose first part is `album`, in the order of the record;
    /// none when it is not one.
    pub(super) fn compilation_rows(&mut self, album: i64) -> Vec<TrackRow> {
        let parts = crate::copies::parts_with(self.groups(), album);
        let mut rows: Vec<TrackRow> = parts.into_iter().flat_map(|id| self.api.album_track_rows(id)).collect();
        crate::copies::in_record_order(&mut rows);
        rows
    }

    /// Whether the entry for `album` on the page in front is a whole compilation.
    pub(super) fn is_compilation(&mut self, album: i64) -> bool {
        self.page().various.contains_key(&album)
    }
}
