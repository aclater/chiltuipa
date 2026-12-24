//! The lyrics page: the words of the playing song as a sheet, following the music.
//!
//! Invariants: the facade's answer is read only when the lyrics revision changed or while it says
//! it is searching; between two lines nothing is asked and nothing is redrawn (no redraw when
//! idle). The sheet is rebuilt only when the sung line or the answer changed, and then it scrolls
//! to keep the sung line in view. Every text reaches the sheet through `ui::fit`.

use super::{App, Sheet};
use crate::ui::fit;
use chilpa_lyricview::{parse, rows, Page, Status};

/// What the open page was last drawn from.
pub struct LyricPage {
    title: String,
    page: Page,
    revision: u64,
    at: i32,
    fresh: bool,
}

impl App {
    /// Opens the page for what plays.
    pub(super) fn open_lyrics(&mut self) {
        let title = self.api.t("Lyrics");
        self.menu = None;
        self.lyricpage = Some(LyricPage { title: title.clone(), page: Page::default(), revision: 0, at: i32::MIN, fresh: false });
        self.sheet = Some(Sheet { title, lines: Vec::new(), top: 0 });
        self.lyrics_refresh(true);
    }

    /// `:lyrics reject` and `:lyrics source`: ask another source, for the document shown.
    pub(super) fn lyrics_other(&mut self, reject: bool) -> Result<(), String> {
        let page = parse(&self.api.lyrics_json()).map_err(|e| e.to_string())?;
        let done = match (page.status, reject, page.can_change_source) {
            (Status::Found, true, _) => self.api.reject_lyrics(&page.revision),
            (Status::Found, false, true) => self.api.change_lyrics_source(&page.revision),
            _ => false,
        };
        if done {
            self.notice = self.api.t("Looking for other lyrics");
            Ok(())
        } else {
            Err(self.api.t("There are no other lyrics to look for"))
        }
    }

    /// Follows the song while the page is open; true when the page changed.
    pub(super) fn lyrics_tick(&mut self) -> bool {
        let open = matches!((&self.lyricpage, &self.sheet), (Some(l), Some(s)) if s.title == l.title);
        if !open {
            self.lyricpage = None;
            return false;
        }
        self.lyrics_refresh(false)
    }

    fn lyrics_refresh(&mut self, first: bool) -> bool {
        let seen = self.lyrics_seen;
        let at = self.lyric_at;
        let Some(state) = &self.lyricpage else { return false };
        let searching = state.page.status == Status::Searching;
        if !first && state.fresh && state.revision == seen && state.at == at && !searching {
            return false;
        }
        let reload = first || !state.fresh || state.revision != seen || searching;
        let page = if reload {
            match parse(&self.api.lyrics_json()) {
                Ok(page) => page,
                Err(why) => {
                    self.notice = why.to_string();
                    Page::default()
                }
            }
        } else {
            state.page.clone()
        };
        let shown = rows(&page, at);
        let (Some(state), Some(sheet)) = (&mut self.lyricpage, &mut self.sheet) else { return false };
        let columns = usize::from(crossterm::terminal::size().map_or(80, |(w, _)| w));
        let room = columns.saturating_sub(columns / 4 + 8).max(12);
        sheet.lines = shown.rows.iter().map(|(k, v)| (k.clone(), fit(v, room).trim_end().to_string())).collect();
        // Keep the sung line about a third of the way down.
        sheet.top = shown.focus.saturating_sub(4).min(sheet.lines.len().saturating_sub(1));
        (state.page, state.revision, state.at, state.fresh) = (page, seen, at, true);
        true
    }
}
