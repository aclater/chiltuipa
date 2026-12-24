//! The music servers page as data: the servers Chilpa lists, the steps of
//! adding one, and the password being typed.
//!
//! Nothing is stored or judged here. The rows are `Chilpa::servers()` as it
//! answers, the steps are `ServerSetup::step` as it reports them, and every
//! action is returned as a [`Request`] for the program to carry out through
//! the facade.
//!
//! Invariants: a password lives only in a [`Secret`], which has no `Debug`
//! text, no `Clone`, no `Display` and is wiped when dropped; it leaves the
//! page only through [`Model::with_secret`], into the facade's own call, and
//! is cleared as soon as the setup is past the sign-in, fails, ends or the
//! page closes; no request, notice or row carries it. The cursor is on a
//! row or a field, never nowhere while there is one.

use chilpa_api::{ServerRow, ServerSetup};
use chilpa_i18n::{t, t_args};

/// A typed password. It cannot be printed, cloned or compared, and its
/// bytes are overwritten when it is dropped.
#[derive(Default)]
pub struct Secret(String);

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(hidden)")
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        let mut bytes = std::mem::take(&mut self.0).into_bytes();
        bytes.fill(0);
        std::hint::black_box(&bytes);
    }
}

impl Secret {
    pub fn push(&mut self, c: char) {
        self.0.push(c);
    }
    pub fn pop(&mut self) {
        self.0.pop();
    }
    /// How many characters, for the dots.
    pub fn len(&self) -> usize {
        self.0.chars().count()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// A key of the page, independent of the terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Char(char),
    Backspace,
    Up,
    Down,
    Tab,
    Enter,
    Esc,
}

/// What the page asks the program to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    Nothing,
    Close,
    Sync(i64),
    Enable(i64, bool),
    /// Say what removing it takes with it, then ask (`Model::confirm_removal`).
    AskRemoval(i64),
    Remove(i64),
    /// `subsonic`, `jellyfin` or `plex`.
    Begin(&'static str),
    Address(String),
    /// Sign in with the typed password (read through `with_secret`).
    SignIn { user: String, as_key: bool },
    SendPassword { user: String, only_here: bool },
    Pick(String),
    Libraries(Vec<String>),
    CancelSetup,
}

/// What `ServerSetup` says that the page shows; no field holds a secret.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Step {
    pub name: String,
    pub error: String,
    pub busy: bool,
    pub product: String,
    pub code: String,
    pub link: String,
    pub api_key: bool,
    pub choices: Vec<(String, String, String)>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Mode {
    List,
    Kind,
    Remove(i64, String),
    Setup,
}

/// One server row as drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub id: i64,
    pub enabled: bool,
    pub name: String,
    /// Under the name: what it is, where it is, and how it stands.
    pub text: String,
    /// Words, never a colour alone: "does not answer", "off", "syncing", "plain http".
    pub marks: String,
}

#[derive(Debug, Default)]
pub struct Model {
    pub rows: Vec<Row>,
    pub at: usize,
    pub mode: Option<Mode>,
    pub step: Step,
    pub notice: String,
    /// Text typed at the address or the user step.
    pub field: String,
    pub user: String,
    secret: Secret,
    /// 0 user, 1 password, 2 the key switch.
    pub focus: usize,
    pub as_key: bool,
    pub picked: Vec<bool>,
}

pub fn rows(servers: &[ServerRow]) -> Vec<Row> {
    servers
        .iter()
        .map(|s| {
            let mut marks = Vec::new();
            if !s.enabled {
                marks.push(t("off"));
            } else if s.syncing {
                marks.push(t("syncing"));
            } else if !s.reachable {
                marks.push(t("does not answer"));
            }
            if s.unencrypted {
                marks.push(t("plain http"));
            }
            let what = if s.product.is_empty() { s.address.clone() } else { format!("{} · {}", s.product, s.address) };
            Row { id: s.id, enabled: s.enabled, name: s.name.clone(), text: format!("{} · {}", what, s.state), marks: marks.join(", ") }
        })
        .collect()
}

impl Model {
    pub fn new(servers: &[ServerRow]) -> Self {
        Model { rows: rows(servers), mode: Some(Mode::List), ..Model::default() }
    }

    pub fn mode(&self) -> &Mode {
        self.mode.as_ref().unwrap_or(&Mode::List)
    }

    pub fn current(&self) -> Option<&Row> {
        self.rows.get(self.at)
    }

    /// The password, to hand to the facade's own call and nowhere else.
    pub fn with_secret<R>(&self, f: impl FnOnce(&str) -> R) -> R {
        f(&self.secret.0)
    }

    pub fn secret_len(&self) -> usize {
        self.secret.len()
    }

    /// The servers again, from the facade.
    pub fn update(&mut self, servers: &[ServerRow]) {
        let id = self.current().map(|r| r.id);
        self.rows = rows(servers);
        self.at = id.and_then(|id| self.rows.iter().position(|r| r.id == id)).unwrap_or(self.at).min(self.rows.len().saturating_sub(1));
    }

    /// The setup as the facade reports it. A setup that ended brings the list
    /// back; one past the sign-in lets go of the password.
    pub fn follow(&mut self, setup: &ServerSetup) {
        if !matches!(self.mode(), Mode::Setup) {
            return;
        }
        let step = Step {
            name: setup.step.clone(),
            error: setup.error.clone(),
            busy: setup.busy,
            product: setup.product.clone(),
            code: setup.code.clone(),
            link: setup.link.clone(),
            api_key: setup.api_key,
            choices: setup.choices.clone(),
        };
        if step.name == "libraries" && self.step.name != "libraries" {
            self.picked = vec![true; step.choices.len()];
            self.at = 0;
        }
        if !step.error.is_empty() && step.error != self.step.error {
            self.secret = Secret::default();
        }
        if !matches!(step.name.as_str(), "signin" | "password") {
            self.secret = Secret::default();
        }
        match step.name.as_str() {
            "idle" => self.mode = Some(Mode::List),
            "done" => {
                self.notice = t_args("Added \"{}\".", &[&step.product]);
                self.mode = Some(Mode::List);
            }
            _ => {}
        }
        self.step = step;
    }

    /// What removing the server takes with it, from `Chilpa::server_removal` (JSON), asked for before it goes.
    pub fn confirm_removal(&mut self, id: i64, json: &str) {
        let v: Vec<i64> = ["tracks", "albums", "playlists"].iter().map(|k| json_number(json, k)).collect();
        let name = self.rows.iter().find(|r| r.id == id).map(|r| r.name.clone()).unwrap_or_default();
        let text = t_args("Remove \"{}\"? {} tracks, {} albums and {} playlists leave the library. y removes, any other key keeps it.", &[&name, &v[0].to_string(), &v[1].to_string(), &v[2].to_string()]);
        self.mode = Some(Mode::Remove(id, text));
    }

    fn start(&mut self, provider: &'static str) -> Request {
        self.field.clear();
        self.user.clear();
        self.secret = Secret::default();
        self.focus = 0;
        self.as_key = false;
        self.step = Step { name: if provider == "plex" { "code" } else { "address" }.into(), ..Step::default() };
        self.mode = Some(Mode::Setup);
        Request::Begin(provider)
    }

    pub fn input(&mut self, input: Input) -> Request {
        match self.mode.take().unwrap_or(Mode::List) {
            Mode::List => {
                self.mode = Some(Mode::List);
                self.list_input(input)
            }
            Mode::Kind => {
                self.mode = Some(Mode::List);
                match input {
                    Input::Char('1') => self.start("subsonic"),
                    Input::Char('2') => self.start("jellyfin"),
                    Input::Char('3') => self.start("plex"),
                    Input::Esc => Request::Nothing,
                    _ => {
                        self.mode = Some(Mode::Kind);
                        Request::Nothing
                    }
                }
            }
            Mode::Remove(id, _) => {
                self.mode = Some(Mode::List);
                if input == Input::Char('y') {
                    self.notice = t("Removing the server.");
                    Request::Remove(id)
                } else {
                    Request::Nothing
                }
            }
            Mode::Setup => {
                self.mode = Some(Mode::Setup);
                self.setup_input(input)
            }
        }
    }

    fn list_input(&mut self, input: Input) -> Request {
        self.notice.clear();
        let last = self.rows.len().saturating_sub(1);
        let id = self.current().map(|r| (r.id, r.enabled));
        match input {
            Input::Up | Input::Char('k') => self.at = self.at.saturating_sub(1),
            Input::Down | Input::Char('j') => self.at = (self.at + 1).min(last),
            Input::Char('a') => self.mode = Some(Mode::Kind),
            Input::Char('s') => return id.map_or(Request::Nothing, |(id, _)| Request::Sync(id)),
            Input::Char('d') => return id.map_or(Request::Nothing, |(id, on)| Request::Enable(id, !on)),
            Input::Char('x') => return id.map_or(Request::Nothing, |(id, _)| Request::AskRemoval(id)),
            Input::Esc | Input::Char('q') => return Request::Close,
            _ => {}
        }
        Request::Nothing
    }

    fn setup_input(&mut self, input: Input) -> Request {
        if input == Input::Esc {
            self.secret = Secret::default();
            self.mode = Some(Mode::List);
            return Request::CancelSetup;
        }
        if self.step.busy {
            return Request::Nothing;
        }
        match self.step.name.as_str() {
            "address" => match input {
                Input::Char(c) => self.field.push(c),
                Input::Backspace => drop(self.field.pop()),
                Input::Enter if !self.field.trim().is_empty() => return Request::Address(self.field.trim().to_string()),
                _ => {}
            },
            "signin" => {
                let slots = if self.step.api_key { 3 } else { 2 };
                match (input, self.focus) {
                    (Input::Tab | Input::Down, _) => self.focus = (self.focus + 1) % slots,
                    (Input::Up, _) => self.focus = (self.focus + slots - 1) % slots,
                    (Input::Char(' '), 2) => self.as_key = !self.as_key,
                    (Input::Char(c), 0) => self.user.push(c),
                    (Input::Char(c), 1) => self.secret.push(c),
                    (Input::Backspace, 0) => drop(self.user.pop()),
                    (Input::Backspace, 1) => self.secret.pop(),
                    (Input::Enter, _) if !self.secret.is_empty() => return Request::SignIn { user: self.user.clone(), as_key: self.as_key },
                    _ => {}
                }
            }
            "password" => match input {
                Input::Char('y') => return Request::SendPassword { user: self.user.clone(), only_here: true },
                Input::Char('n') => {
                    self.secret = Secret::default();
                    self.mode = Some(Mode::List);
                    return Request::CancelSetup;
                }
                _ => {}
            },
            "servers" => {
                let last = self.step.choices.len().saturating_sub(1);
                match input {
                    Input::Up => self.at = self.at.saturating_sub(1),
                    Input::Down => self.at = (self.at + 1).min(last),
                    Input::Enter => return self.step.choices.get(self.at).map_or(Request::Nothing, |c| Request::Pick(c.0.clone())),
                    _ => {}
                }
            }
            "libraries" => {
                let last = self.step.choices.len().saturating_sub(1);
                match input {
                    Input::Up => self.at = self.at.saturating_sub(1),
                    Input::Down => self.at = (self.at + 1).min(last),
                    Input::Char(' ') => {
                        if let Some(p) = self.picked.get_mut(self.at) {
                            *p = !*p;
                        }
                    }
                    Input::Enter => {
                        let ids = self.step.choices.iter().zip(&self.picked).filter(|(_, p)| **p).map(|(c, _)| c.0.clone()).collect();
                        return Request::Libraries(ids);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        Request::Nothing
    }

    /// The words of the page under its title: what the keys do now.
    pub fn keys(&self) -> String {
        match (self.mode(), self.step.name.as_str()) {
            (Mode::List, _) => t("↑↓ move · a add · s sync · d turn off or on · x remove · Esc close"),
            (Mode::Kind, _) => t("1 Navidrome or another OpenSubsonic server · 2 Jellyfin · 3 Plex · Esc back"),
            (Mode::Remove(..), _) => t("y removes · any other key keeps it"),
            (Mode::Setup, "libraries") => t("↑↓ move · Space choose · Enter add the server · Esc cancel"),
            (Mode::Setup, "servers") => t("↑↓ move · Enter choose · Esc cancel"),
            (Mode::Setup, "password") => t("y sends the password · n cancels"),
            (Mode::Setup, _) => t("Enter go on · Tab next field · Esc cancel"),
        }
    }
}

/// A whole number under a key of the flat JSON `server_removal` gives; 0 when it is not there.
fn json_number(json: &str, key: &str) -> i64 {
    let pattern = format!("\"{key}\":");
    json.find(&pattern).map(|i| json[i + pattern.len()..].chars().take_while(char::is_ascii_digit).collect::<String>()).and_then(|n| n.parse().ok()).unwrap_or(0)
}

#[cfg(test)]
mod tests;
