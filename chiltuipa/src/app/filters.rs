//! The page of genres and saved filters: pick a genre or a filter kept under
//! a name and the Library shows only what it matches. Filters are Chilpa's
//! own catalog (`saved_queries`), so what is saved here is there too, and the
//! other way round; this keeps no format of its own.
//!
//! Invariants: while the page is open it takes every key (a Control key and
//! the colon still go on, so quitting and the command line work); the cursor
//! is always on a row that can be chosen, never on a heading; deleting a saved
//! filter needs the same key twice in a row on the same row; the catalog is
//! read again after every change, so the page shows what is stored.

use super::App;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// How many genres are listed, the most common first.
const GENRES: usize = 500;

/// One line of the page.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    Heading(String),
    Saved { id: String, name: String },
    Genre { name: String, count: usize },
}

impl Entry {
    /// What the line says; the same text is drawn and read out.
    pub fn text(&self) -> String {
        match self {
            Entry::Heading(text) | Entry::Saved { name: text, .. } => text.clone(),
            Entry::Genre { name, count } => format!("{name} ({count})"),
        }
    }
}

/// The open page.
pub struct Picker {
    pub entries: Vec<Entry>,
    pub cursor: usize,
    /// The first line on screen.
    pub top: usize,
    /// A saved filter that the next `d` deletes.
    pub(super) doomed: Option<String>,
}

impl Picker {
    fn chosen(&self) -> Option<&Entry> {
        self.entries.get(self.cursor).filter(|e| !matches!(e, Entry::Heading(_)))
    }

    /// Moves `by` lines that can be chosen in `direction`; stops at the end.
    fn step(&mut self, direction: isize, by: usize) {
        let mut at = self.cursor;
        for _ in 0..by {
            let mut next = at as isize + direction;
            while next >= 0 && (next as usize) < self.entries.len() && matches!(self.entries[next as usize], Entry::Heading(_)) {
                next += direction;
            }
            if next < 0 || next as usize >= self.entries.len() {
                break;
            }
            at = next as usize;
        }
        self.cursor = at;
    }

    /// The first line that can be chosen, or the first line when there is none.
    fn first(&mut self) {
        self.cursor = self.entries.iter().position(|e| !matches!(e, Entry::Heading(_))).unwrap_or(0);
    }

    fn last(&mut self) {
        self.cursor = self.entries.iter().rposition(|e| !matches!(e, Entry::Heading(_))).unwrap_or(0);
    }
}

/// The filter text that lists one genre; a quote in the name is escaped.
pub(super) fn genre_filter(name: &str) -> String {
    format!("genre:\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\""))
}

impl App {
    /// Reads the genres and the saved filters and opens the page.
    pub(super) fn open_filters(&mut self) {
        self.menu = None;
        self.sheet = None;
        self.notice.clear();
        let saved = match self.api.saved_queries() {
            Ok(catalog) => catalog.entries,
            Err(why) => {
                self.notice = why;
                Vec::new()
            }
        };
        let genres = self.api.genres(GENRES);
        let mut entries = vec![Entry::Heading(self.api.t("Saved queries"))];
        if saved.is_empty() {
            entries.push(Entry::Heading(format!("  {}", self.api.t("No saved filters yet. Type :savefilter and a name."))));
        }
        entries.extend(saved.into_iter().map(|q| Entry::Saved { id: q.id, name: q.name }));
        entries.push(Entry::Heading(self.api.t("Genres")));
        if genres.is_empty() {
            entries.push(Entry::Heading(format!("  {}", self.api.t("No genres in the library yet."))));
        }
        entries.extend(genres.into_iter().map(|(name, count)| Entry::Genre { name, count }));
        let mut picker = Picker { entries, cursor: 0, top: 0, doomed: None };
        picker.first();
        self.picker = Some(picker);
    }

    /// The title of the page.
    pub fn picker_title(&self) -> String {
        self.api.t("Genres and saved filters")
    }

    /// Handles a key while the page is open; true when it was used.
    pub(super) fn picker_key(&mut self, event: &KeyEvent) -> bool {
        let Some(picker) = &mut self.picker else { return false };
        if event.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) || event.code == KeyCode::Char(':') {
            return false;
        }
        let mut delete = false;
        match event.code {
            KeyCode::Esc | KeyCode::Left | KeyCode::Backspace => self.picker = None,
            KeyCode::Down | KeyCode::Char('j') => picker.step(1, 1),
            KeyCode::Up | KeyCode::Char('k') => picker.step(-1, 1),
            KeyCode::PageDown => picker.step(1, 10),
            KeyCode::PageUp => picker.step(-1, 10),
            KeyCode::Home => picker.first(),
            KeyCode::End => picker.last(),
            KeyCode::Enter | KeyCode::Right => self.picker_apply(),
            KeyCode::Char('d') | KeyCode::Delete => delete = true,
            _ => {}
        }
        if delete {
            self.picker_delete();
        } else if let Some(picker) = &mut self.picker {
            picker.doomed = None;
        }
        true
    }

    /// Filters the Library by the line under the cursor and closes the page.
    fn picker_apply(&mut self) {
        let Some(picker) = &self.picker else { return };
        let text = match picker.chosen() {
            Some(Entry::Genre { name, .. }) => genre_filter(name),
            Some(Entry::Saved { id, .. }) => match self.api.saved_query(id) {
                Ok(text) => text,
                Err(why) => {
                    self.notice = why;
                    return;
                }
            },
            _ => return,
        };
        self.picker = None;
        self.apply_filter(&text);
    }

    /// The first `d` on a saved filter asks; the second deletes it.
    fn picker_delete(&mut self) {
        let Some(picker) = &mut self.picker else { return };
        let Some(Entry::Saved { id, name }) = picker.chosen().cloned() else {
            self.notice = self.api.t("Only a saved query can be deleted.");
            return;
        };
        if picker.doomed.as_deref() != Some(id.as_str()) {
            picker.doomed = Some(id);
            self.notice = self.api.t("Delete the saved query “{}”?").replacen("{}", &name, 1) + " d";
            return;
        }
        let result = self.api.remove_query(&id);
        self.open_filters();
        match result {
            Ok(_) => self.notice = self.api.t("Delete saved query") + ": " + &name,
            Err(why) => self.notice = why,
        }
    }

    /// `:filters`, `:genres` and `:savefilter name`.
    pub(super) fn filter_command(&mut self, word: &str, rest: &str) -> Option<Result<(), String>> {
        match word {
            "filters" | "genres" if rest.is_empty() => {
                self.open_filters();
                Some(Ok(()))
            }
            "savefilter" => Some(self.save_filter(rest)),
            _ => None,
        }
    }

    fn save_filter(&mut self, name: &str) -> Result<(), String> {
        if self.filter_text.is_empty() {
            return Err(self.api.t("No filter to save. Use :filter first."));
        }
        let text = self.filter_text.clone();
        self.api.save_query(name, &text)?;
        self.notice = self.api.t("Saved filter “{}”").replacen("{}", name.trim(), 1);
        Ok(())
    }
}
