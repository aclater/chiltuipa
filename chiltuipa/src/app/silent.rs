//! The fold of silent filler tracks on a record's page (see `crate::silent`):
//! built when the page is read, opened in place by Enter, and left out of
//! playback only when the setting says so.

use super::{App, Item, Rows};
use chilpa_api::TrackRow;

impl App {
    /// The page's items with each run of filler tracks as one `Item::Silent`.
    pub(super) fn fold_silent(items: Vec<Item>) -> Vec<Item> {
        let mut out = Vec::with_capacity(items.len());
        let mut rest = items.into_iter().peekable();
        while let Some(item) = rest.next() {
            let Item::Track { row, key } = item else {
                out.push(item);
                continue;
            };
            if !(key.is_empty() && crate::silent::is_filler(&row.title, row.duration_ms)) {
                out.push(Item::Track { row, key });
                continue;
            }
            let mut run = vec![row];
            while let Some(Item::Track { row, key }) = rest.peek() {
                if !(key.is_empty() && crate::silent::is_filler(&row.title, row.duration_ms)) {
                    break;
                }
                let Some(Item::Track { row, .. }) = rest.next() else { break };
                run.push(row);
            }
            if run.len() >= crate::silent::FEWEST {
                out.push(Item::Silent(run));
            } else {
                out.extend(run.into_iter().map(|row| Item::Track { row, key: String::new() }));
            }
        }
        out
    }

    /// Enter on the fold: its tracks take its place, the cursor on the first.
    pub(super) fn open_silent(&mut self) {
        let page = self.page();
        let cursor = page.cursor;
        let Rows::Mixed(items) = &mut page.rows else { return };
        if !matches!(items.get(cursor), Some(Item::Silent(_))) {
            return;
        }
        let Item::Silent(rows) = items.remove(cursor) else { return };
        items.splice(cursor..cursor, rows.into_iter().map(|row| Item::Track { row, key: String::new() }));
    }

    /// The text of the fold: "84 silent tracks".
    pub fn silent_label(&self, rows: &[TrackRow]) -> String {
        let n = rows.len();
        self.api.tf("{} silent track", "{} silent tracks", n as i64, &[&n.to_string()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(title: &str, ms: u64) -> Item {
        Item::Track { row: TrackRow { id: 0, path: String::new(), title: title.into(), artist: String::new(), album: String::new(), album_id: 0, disc: 1, number: 1, duration_ms: ms, plays: 0, quality: Default::default(), bit_depth: None, artwork_path: String::new(), available: true, composer: String::new(), disc_subtitle: String::new(), work: String::new(), composer_target: String::new(), groups: None, explicit: None, ai_generated: None, credits: None }, key: String::new() }
    }

    #[test]
    fn a_run_becomes_one_line_and_the_hidden_song_stays() {
        let mut items = vec![song("One", 200_000)];
        items.extend((0..84).map(|_| song("[silence]", 4_000)));
        items.push(song("Hidden", 28_000));
        let folded = App::fold_silent(items);
        assert_eq!(folded.len(), 3);
        assert!(matches!(&folded[1], Item::Silent(rows) if rows.len() == 84));
        assert!(matches!(&folded[2], Item::Track { row, .. } if row.title == "Hidden"));
    }

    #[test]
    fn a_short_run_and_a_heading_leave_the_rows_alone() {
        let items = vec![song("[silence]", 4_000), song("[silence]", 4_000), Item::Heading("Disc 2".into()), song("[silence]", 4_000)];
        let folded = App::fold_silent(items);
        assert_eq!(folded.len(), 4);
        assert!(folded.iter().all(|item| !matches!(item, Item::Silent(_))));
    }
}
