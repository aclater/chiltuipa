//! The music servers page's seam: opens it, hands it the keys, and carries out
//! what it asks through the facade.
//!
//! Invariants: the page is `Some` exactly while it is open and then takes every
//! key it uses; the quit chords pass through; every action goes through the
//! facade (`sync_server`, `set_server_enabled`, `remove_server`, `setup_*`), so
//! Chilpa alone writes the library and keeps the passwords, in its own store;
//! the typed password goes from the page into the facade's call and nowhere
//! else (no log, no message, no copy), and the setup is cancelled when the
//! page closes.

use super::App;
use chilpa_serverlist::{Model, Request};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

impl App {
    pub(super) fn open_servers(&mut self) {
        self.sheet = None;
        self.menu = None;
        self.queue = None;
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

    pub(super) fn servers_key(&mut self, event: KeyEvent) {
        let Some(input) = chilpa_tui_serverlist::input(event) else { return };
        let Some(mut page) = self.servers_page.take() else { return };
        match page.input(input) {
            Request::Nothing => {}
            Request::Close => {
                self.api.setup_cancel();
                return;
            }
            Request::Sync(id) => self.api.sync_server(id),
            Request::Enable(id, on) => {
                self.api.set_server_enabled(id, on);
            }
            Request::AskRemoval(id) => page.confirm_removal(id, &self.api.server_removal(id)),
            Request::Remove(id) => {
                self.api.remove_server(id);
            }
            Request::Begin(provider) => self.api.setup_server(provider),
            Request::Address(address) => self.api.setup_address(&address),
            Request::SignIn { user, as_key } => page.with_secret(|secret| self.api.setup_sign_in(&user, secret, as_key)),
            Request::SendPassword { user, only_here } => page.with_secret(|secret| self.api.setup_send_password(&user, secret, only_here)),
            Request::Pick(identity) => self.api.setup_pick_server(&identity),
            Request::Libraries(ids) => {
                self.api.setup_finish(&ids);
            }
            Request::CancelSetup => self.api.setup_cancel(),
        }
        page.follow(self.api.server_setup());
        self.servers_page = Some(page);
    }

    /// The servers and the setup again, from the facade. True when what is drawn changed.
    pub fn servers_tick(&mut self) -> bool {
        let servers = self.api.servers();
        let setup = self.api.server_setup().clone();
        let Some(page) = &mut self.servers_page else { return false };
        let before = format!("{:?}{:?}{}{}", page.rows, page.step, page.notice, page.at);
        page.update(&servers);
        page.follow(&setup);
        before != format!("{:?}{:?}{}{}", page.rows, page.step, page.notice, page.at)
    }
}
