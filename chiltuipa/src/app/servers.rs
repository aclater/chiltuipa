//! The music servers page's seam: opens it, hands it the keys, and carries out
//! what it asks through the facade.
//!
//! Invariants: the page is `Some` exactly while it is open and then takes every
//! key it uses; a chord it does not use goes on to the facade's keymap, and the
//! quit chords always do; a key held down (repeat) is ignored, so a held key can
//! never answer a question; every action goes through the facade
//! (`sync_server`, `set_server_enabled`, `remove_server`, `setup_*`), so Chilpa
//! alone writes the library and keeps the passwords, in its own store; the typed
//! password goes from the page into the facade's call and nowhere else (no log,
//! no message, no copy), and the setup is cancelled when the page closes; the
//! notice says what the facade answered, not what was asked.

use super::App;
use chilpa_i18n::t_args;
use chilpa_serverlist::{Model, Request};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

/// What the notice says after `s`: the facade was asked, nothing is claimed about the outcome.
pub fn asked_to_sync(name: &str) -> String {
    t_args("Asked to sync \"{}\".", &[name])
}

impl App {
    pub(super) fn open_servers(&mut self) {
        self.sheet = None;
        self.menu = None;
        self.queue = None;
        self.immersive = false;
        let servers = self.api.servers();
        self.servers_page = Some(Model::new(&servers));
    }

    /// Whether a key leaves the open page alone: the global quit chords, so the program can always be left.
    pub fn servers_passes(&mut self, event: &KeyEvent) -> bool {
        use chilpa_api::{Pressed, Scope};
        if event.code == KeyCode::Char('c') && event.modifiers == KeyModifiers::CONTROL {
            return true;
        }
        let chord = event.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
        chord && matches!(self.pressed(if self.immersive { Scope::Immersive } else { Scope::Window }, event), Pressed::Run("nav.quit"))
    }

    /// True when the page took the key; false when it goes on to the facade's keymap (a chord the page does not use).
    pub(super) fn servers_key(&mut self, event: KeyEvent) -> bool {
        if event.kind == KeyEventKind::Repeat {
            return true;
        }
        let Some(input) = chilpa_tui_serverlist::input(event) else {
            return !event.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
        };
        let Some(mut page) = self.servers_page.take() else { return true };
        let said = match page.input(input) {
            Request::Nothing => None,
            Request::Close => {
                self.api.setup_cancel();
                return true;
            }
            Request::Sync(id) => {
                self.api.sync_server(id);
                Some(asked_to_sync(&page.name_of(id)))
            }
            Request::Enable(id, on) => {
                let name = page.name_of(id);
                Some(match (self.api.set_server_enabled(id, on), on) {
                    (true, true) => t_args("Turned \"{}\" on.", &[&name]),
                    (true, false) => t_args("Turned \"{}\" off.", &[&name]),
                    (false, _) => t_args("\"{}\" could not be turned on or off.", &[&name]),
                })
            }
            Request::AskRemoval(id) => {
                page.confirm_removal(id, &self.api.server_removal(id));
                None
            }
            Request::Remove(id) => {
                let name = page.name_of(id);
                Some(if self.api.remove_server(id) { t_args("Removing \"{}\".", &[&name]) } else { t_args("\"{}\" could not be removed now; another removal may be under way.", &[&name]) })
            }
            Request::Begin(provider) => {
                self.api.setup_server(provider);
                None
            }
            Request::Address(address) => {
                self.api.setup_address(&address);
                None
            }
            Request::SignIn { user, as_key } => {
                page.with_secret(|secret| self.api.setup_sign_in(&user, secret, as_key));
                None
            }
            Request::SendPassword { user, only_here } => {
                page.with_secret(|secret| self.api.setup_send_password(&user, secret, only_here));
                None
            }
            Request::Pick(identity) => {
                self.api.setup_pick_server(&identity);
                None
            }
            Request::Libraries(ids) => {
                self.api.setup_finish(&ids);
                None
            }
            Request::CancelSetup => {
                self.api.setup_cancel();
                None
            }
        };
        if let Some(said) = said {
            page.notice = said;
        }
        page.follow(self.api.server_setup());
        self.servers_page = Some(page);
        true
    }

    /// The servers and the setup again, from the facade, only while the page is open. True when what is drawn changed.
    pub fn servers_tick(&mut self) -> bool {
        if self.servers_page.is_none() {
            return false;
        }
        let servers = self.api.servers();
        let setup = self.api.server_setup().clone();
        let Some(page) = &mut self.servers_page else { return false };
        let rows = page.update(&servers);
        page.follow(&setup) | rows
    }
}
