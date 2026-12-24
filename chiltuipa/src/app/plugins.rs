//! The plugins page's seam: opens it, hands it the keys, and carries out
//! what it asks through the facade.
//!
//! Invariants: the page is `Some` exactly while it is open and then takes
//! every key it uses; a key it does not use leaves it open, and the quit
//! chords pass through; every step goes through `plugin_center_command`, so
//! the facade alone decides what is allowed and writes the plugins' files;
//! a plugin is turned on only with the revision of the review the facade
//! made; the page reads the facade's document only while it is open.

use super::App;
use chilpa_plugins::{Model, Request};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use serde_json::json;

impl App {
    pub(super) fn open_plugins(&mut self) {
        self.sheet = None;
        self.menu = None;
        self.queue = None;
        self.plugins_seen = None;
        self.immersive = false;
        let document = self.api.plugin_center_json();
        let snapshot = chilpa_plugins::read(&document).unwrap_or_default();
        self.plugins = Some(Model::new(snapshot));
    }

    /// Whether a key leaves the open page alone: the global quit chords, so the program can always be left.
    pub fn plugins_passes(&mut self, event: &KeyEvent) -> bool {
        use chilpa_api::{Pressed, Scope};
        if event.code == KeyCode::Char('c') && event.modifiers == KeyModifiers::CONTROL {
            return true;
        }
        let chord = event.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
        chord && matches!(self.pressed(if self.immersive { Scope::Immersive } else { Scope::Window }, event), Pressed::Run("nav.quit"))
    }

    /// Whether the page took the key; a key it does not map goes on the way it would without the page.
    pub(super) fn plugins_key(&mut self, event: KeyEvent) -> bool {
        let Some(input) = chilpa_tui_plugins::input(event) else { return false };
        let Some(mut page) = self.plugins.take() else { return false };
        match page.input(input) {
            Request::Nothing => {}
            Request::Close => return true,
            Request::Review(id) => self.api.plugin_center_command("review_permissions", &json!({"id": id}).to_string()),
            Request::Enable { id, revision } => self.api.plugin_center_command("enable", &json!({"id": id, "permission_revision": revision}).to_string()),
            Request::Disable(id) => self.api.plugin_center_command("disable", &json!({"id": id}).to_string()),
            Request::Uninstall(id) => self.api.plugin_center_command("uninstall", &json!({"id": id}).to_string()),
        }
        self.plugins = Some(page);
        true
    }

    /// The facade's document again, when it changed; true when the page now shows something else.
    pub fn plugins_refresh(&mut self) -> bool {
        if self.plugins.is_none() {
            return false;
        }
        let waited = self.plugins.as_mut().is_some_and(|page| page.tick());
        let Some((revision, document)) = self.api.plugin_center_snapshot(self.plugins_seen) else { return waited };
        self.plugins_seen = Some(revision);
        let Ok(snapshot) = chilpa_plugins::read(&document) else { return waited };
        if let Some(page) = &mut self.plugins {
            page.update(snapshot);
        }
        true
    }
}
