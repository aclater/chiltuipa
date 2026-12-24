//! The page about a track and its album: tags, credits, quality, signal path and the text Chilpa
//! fetches about them, over the page as a sheet.
//!
//! Invariants: opening and refreshing only ask the facade, which answers at once and fills in
//! what needs the network on its own thread, so no key waits on a server. While an answer says
//! it is loading, each tick asks again; once it is complete nothing is asked and nothing is
//! redrawn. Every text reaches the sheet through `ui::fit`, which drops controls.

use super::{App, Item, Sheet};
use crate::ui::fit;
use chilpa_info::{parse, rows, Part, Path, Row};
use unicode_width::UnicodeWidthStr;

/// The track the page is about and what it was last drawn from.
pub struct Info {
    path: String,
    title: String,
    shown: Vec<Row>,
    /// An answer said it is still being filled in.
    loading: bool,
}

impl App {
    /// Opens the page for the track under the cursor of a list, or the one that plays.
    pub(super) fn open_info(&mut self, path: Option<String>) {
        let cursor = self.page().cursor;
        let path = path
            .or_else(|| match self.item(cursor) {
                Some(Item::Track { row, .. }) => Some(row.path),
                _ => None,
            })
            .unwrap_or_else(|| self.now.path.clone());
        if path.is_empty() {
            self.notice = self.api.t("Nothing to show information about");
            return;
        }
        let title = self.api.t("Track and album information");
        self.menu = None;
        self.info = Some(Info { path, title: title.clone(), shown: Vec::new(), loading: false });
        self.sheet = Some(Sheet { title, lines: Vec::new(), top: 0 });
        self.info_refresh();
    }

    /// Asks again while something is loading; true when the page changed.
    pub(super) fn info_tick(&mut self) -> bool {
        let open = matches!((&self.info, &self.sheet), (Some(i), Some(s)) if s.title == i.title);
        if !open {
            self.info = None;
            return false;
        }
        if !self.info.as_ref().is_some_and(|i| i.loading) {
            return false;
        }
        self.info_refresh()
    }

    fn info_refresh(&mut self) -> bool {
        let Some(path) = self.info.as_ref().map(|i| i.path.clone()) else { return false };
        let answer = |app: &mut App, album: bool| {
            let said = if album { app.api.album_about(&path) } else { app.api.track_about(&path) };
            match parse(&said) {
                Ok(part) => part,
                Err(why) => {
                    app.notice = why.to_string();
                    Part::default()
                }
            }
        };
        let (track, album) = (answer(self, false), answer(self, true));
        let signal = if path == self.now.path {
            Path { source: self.now.source.clone(), output: self.now.output.clone(), status: self.verdict.status.clone(), summary: self.verdict.summary.clone(), processing: self.verdict.processing.clone() }
        } else {
            Path::default()
        };
        let columns = usize::from(crossterm::terminal::size().map_or(80, |(w, _)| w));
        let key = |rows: &[Row]| rows.iter().map(|(k, _)| k.width()).max().unwrap_or(0).min(columns / 2);
        let wide = key(&rows(&track, &album, &signal, 60));
        let room = columns.saturating_sub(wide + 8).max(12);
        let rows = rows(&track, &album, &signal, room);
        let (Some(info), Some(sheet)) = (&mut self.info, &mut self.sheet) else { return false };
        info.loading = track.loading || album.loading;
        if info.shown == rows {
            return false;
        }
        sheet.lines = rows.iter().map(|(k, v)| (k.clone(), fit(v, room).trim_end().to_string())).collect();
        sheet.top = sheet.top.min(sheet.lines.len().saturating_sub(1));
        info.shown = rows;
        true
    }
}
