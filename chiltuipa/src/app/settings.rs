//! The settings page's seam: opens it, hands it the keys, and carries out
//! what it asks through the facade.
//!
//! Invariants: the page is `Some` exactly while it is open and then takes
//! every key but the quit chord (Ctrl+C); a change goes through `App::set`, the same path as `:set`, so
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
        let Some(input) = chilpa_tui_settings::input(event) else { return };
        let Some(mut page) = self.settings.take() else { return };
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
                // A setting may be the switch for ratings: read the marks and the switch again.
                self.marks = None;
                let refused = std::mem::take(&mut self.notice);
                let fresh = chilpa_settings::read_section(&mut self.api, &title.1);
                // Say "Changed" only when the setting reads back as asked.
                let now = fresh.iter().find(|e| e.key == key).map(|e| (e.value.clone(), e.shown()));
                page.notice = match now {
                    _ if !refused.is_empty() => Error::NotHere(title.0).to_string(),
                    Some((read, _)) if read == value => chilpa_i18n::t_args("Changed \"{}\".", &[&title.0]),
                    Some((_, shown)) => chilpa_i18n::t_args("Not saved: \"{}\" is still \"{}\".", &[&title.0, &shown]),
                    None => chilpa_i18n::t_args("Not saved: \"{}\".", &[&title.0]),
                };
                page.replace(&title.1, fresh);
            }
            Request::Maintain { key } => {
                let title = page.current().map(|e| (e.title.clone(), e.section.clone())).unwrap_or_default();
                page.notice = match self.api.maintain(&key) {
                    Some(said) if said.trim().is_empty() => chilpa_i18n::t_args("Started \"{}\".", &[&title.0]),
                    Some(said) => said,
                    None => Error::NotHere(title.0).to_string(),
                };
                page.replace(&title.1, chilpa_settings::read_section(&mut self.api, &title.1));
            }
        }
        self.settings = Some(page);
    }
}

/// Whether a key leaves the open page alone: the global quit chord, so the program can always be left.
impl App {
    pub(super) fn settings_passes(&mut self, event: &KeyEvent) -> bool {
        use chilpa_api::{Pressed, Scope};
        use crossterm::event::{KeyCode, KeyModifiers};
        if event.code == KeyCode::Char('c') && event.modifiers == KeyModifiers::CONTROL {
            return true;
        }
        let chord = event.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
        chord && matches!(self.pressed(if self.immersive { Scope::Immersive } else { Scope::Window }, event), Pressed::Run("nav.quit"))
    }
}
