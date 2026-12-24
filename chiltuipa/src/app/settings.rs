//! The settings page's seam: opens it, hands it the keys, and carries out
//! what it asks through the facade.
//!
//! Invariants: the page is `Some` exactly while it is open and then takes
//! every key; a change goes through `App::set`, the same path as `:set`, so
//! the facade alone writes Chilpa's settings; the search is the facade's
//! (`settings_find`), so its ranking and languages are Chilpa's.

use super::App;
use chilpa_settings::{Error, Model, Request};
use crossterm::event::KeyEvent;

/// How many matches the search keeps.
const FOUND: usize = 200;

impl App {
    pub(super) fn open_settings(&mut self) {
        self.sheet = None;
        self.menu = None;
        self.queue = None;
        self.settings = Some(Model::new(chilpa_settings::read(&mut self.api)));
    }

    pub(super) fn settings_key(&mut self, event: KeyEvent) {
        let (Some(input), Some(mut page)) = (chilpa_tui_settings::input(event), self.settings.take()) else { return };
        match page.input(input) {
            Request::Nothing => {}
            Request::Close => return,
            Request::Search(text) => {
                let keys: Vec<String> = self.api.settings_find(&text, FOUND).into_iter().map(|found| found.key.to_string()).collect();
                page.found(&keys);
            }
            Request::Set { key, value } => {
                let title = page.current().map(|e| (e.title.clone(), e.section.clone())).unwrap_or_default();
                self.notice.clear();
                self.set(&key, &value);
                let refused = std::mem::take(&mut self.notice);
                page.notice = if refused.is_empty() { chilpa_i18n::t_args("Changed \"{}\".", &[&title.0]) } else { Error::NotHere(title.0).to_string() };
                page.replace(&title.1, chilpa_settings::read_section(&mut self.api, &title.1));
            }
            Request::Maintain { key } => {
                let title = page.current().map(|e| (e.title.clone(), e.section.clone())).unwrap_or_default();
                page.notice = self.api.maintain(&key).unwrap_or_else(|| Error::NotHere(title.0).to_string());
                page.replace(&title.1, chilpa_settings::read_section(&mut self.api, &title.1));
            }
        }
        self.settings = Some(page);
    }
}
