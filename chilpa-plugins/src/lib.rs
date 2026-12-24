//! The plugins page as data: the installed plugins from the plugin centre's
//! document, what each one asks to be allowed, and the steps the listener can
//! take (turn on after the permissions were shown, turn off, remove).
//!
//! Nothing is judged here. The rows repeat what the plugin centre reports; a
//! step is returned as a [`Request`] for the program to carry out through the
//! facade, which owns every format and decides whether it is allowed.
//!
//! Invariants: a plugin is turned on only after the permissions of the very
//! revision the facade reviewed were shown and accepted (`Review`, then
//! `Enable` with that revision); removing asks once more; the cursor is on a
//! plugin, and is `None` only when none is installed.

use chilpa_i18n::{t, t_args};
use serde_json::Value;

/// Why a document could not be read.
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// The plugin centre's document is not JSON.
    NotJson,
}

/// One installed plugin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub enabled: bool,
    /// The plugin centre's word for its state ("fine", ...).
    pub state: String,
    /// What the plugin centre says is wrong, or empty.
    pub problem: String,
    /// What it asks to be allowed to do, in words.
    pub permissions: Vec<String>,
}

/// What the plugin centre said, as far as the page uses it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub items: Vec<Item>,
    /// A review it prepared: (plugin id, permissions, revision).
    pub approval: Option<(String, Vec<String>, String)>,
    pub error: String,
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

fn words(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().map(text).collect()
}

/// Reads the plugin centre's document (`plugin_center_json`).
pub fn read(json: &str) -> Result<Snapshot, Error> {
    let doc: Value = serde_json::from_str(json).map_err(|_| Error::NotJson)?;
    let items = doc["installed"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| row["id"].as_str().is_some_and(|id| !id.is_empty()))
        .map(|row| Item {
            id: text(&row["id"]),
            name: text(&row["name"]),
            version: text(&row["version"]),
            description: text(&row["description"]),
            enabled: row["enabled"].as_bool().unwrap_or(false),
            state: text(&row["state"]),
            problem: text(&row["problem"]),
            permissions: words(&row["permissions"]),
        })
        .collect();
    let a = &doc["approval"];
    let approval = a["id"].as_str().map(|id| (id.to_string(), words(&a["permissions"]), text(&a["revision"])));
    Ok(Snapshot { items, approval, error: text(&doc["error"]) })
}

/// A key of the page, independent of the terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    End,
    /// Turn the plugin on, or off when it is on.
    Toggle,
    /// Remove the plugin (asks once more).
    Remove,
    Yes,
    No,
    Esc,
}

/// What the page asks the program to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    Nothing,
    Close,
    /// Have the facade prepare the permission review of this plugin.
    Review(String),
    /// Turn it on; the revision is the one the shown review carried.
    Enable { id: String, revision: String },
    Disable(String),
    Uninstall(String),
}

/// What the page is showing besides the list.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    List,
    /// Waiting for the facade's review of this plugin.
    Reviewing(String),
    /// The permissions are shown; yes turns it on.
    Allow { id: String, permissions: Vec<String>, revision: String },
    ConfirmRemove(String),
}

/// One drawn line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    Heading(String),
    Row { selected: bool, text: String, marks: String },
    Note(String),
}

/// The page.
pub struct Model {
    items: Vec<Item>,
    cursor: Option<usize>,
    step: Step,
    /// What the last step or the facade said; shown under the list.
    pub notice: String,
    room: usize,
}

impl Model {
    pub fn new(snapshot: Snapshot) -> Self {
        let cursor = if snapshot.items.is_empty() { None } else { Some(0) };
        let mut model = Model { items: snapshot.items, cursor, step: Step::List, notice: String::new(), room: 10 };
        model.take_error(&snapshot.error);
        model
    }

    fn take_error(&mut self, error: &str) {
        if !error.is_empty() {
            self.notice = error.to_string();
        }
    }

    pub fn count(&self) -> usize {
        self.items.len()
    }

    pub fn current(&self) -> Option<&Item> {
        self.cursor.and_then(|at| self.items.get(at))
    }

    /// Whether a question (permissions or removal) is open; Esc then answers it before closing the page.
    pub fn asking(&self) -> bool {
        self.step != Step::List
    }

    /// Whether the permissions are on screen and a yes would turn the plugin on.
    pub fn allowing(&self) -> bool {
        matches!(self.step, Step::Allow { .. })
    }

    /// The facade answered again: the cursor stays on the same plugin when it is still there, and a review that was asked for opens.
    pub fn update(&mut self, snapshot: Snapshot) {
        let keep = self.current().map(|i| i.id.clone());
        self.items = snapshot.items;
        let at = keep.as_ref().and_then(|id| self.items.iter().position(|i| i.id == *id));
        self.cursor = at.or(if self.items.is_empty() { None } else { Some(0) });
        if keep.is_some() && at.is_none() {
            self.notice = t("The plugin you were on is gone.");
            self.step = Step::List;
        }
        if let (Step::Reviewing(want), Some((id, permissions, revision))) = (&self.step, snapshot.approval) {
            if *want == id {
                self.step = Step::Allow { id, permissions, revision };
                self.notice.clear();
            }
        }
        self.take_error(&snapshot.error);
    }

    pub fn input(&mut self, input: Input) -> Request {
        match self.step.clone() {
            Step::Allow { id, revision, .. } => {
                return match input {
                    Input::Yes => {
                        self.step = Step::List;
                        self.notice = t("Asked Chilpa to turn the plugin on.");
                        Request::Enable { id, revision }
                    }
                    Input::No | Input::Esc => {
                        self.step = Step::List;
                        self.notice = t("The plugin stays off.");
                        Request::Nothing
                    }
                    _ => Request::Nothing,
                };
            }
            Step::ConfirmRemove(id) => {
                return match input {
                    Input::Yes => {
                        self.step = Step::List;
                        self.notice = t("Asked Chilpa to remove the plugin.");
                        Request::Uninstall(id)
                    }
                    Input::No | Input::Esc => {
                        self.step = Step::List;
                        self.notice = t("The plugin stays.");
                        Request::Nothing
                    }
                    _ => Request::Nothing,
                };
            }
            Step::Reviewing(_) => {
                if matches!(input, Input::Esc | Input::No) {
                    self.step = Step::List;
                }
                return Request::Nothing;
            }
            Step::List => {}
        }
        let last = self.count().saturating_sub(1);
        let jump = self.room.max(1);
        let Some(at) = self.cursor else {
            return if input == Input::Esc { Request::Close } else { Request::Nothing };
        };
        match input {
            Input::Esc => return Request::Close,
            Input::Up => self.cursor = Some(at.saturating_sub(1)),
            Input::Down => self.cursor = Some((at + 1).min(last)),
            Input::PageUp => self.cursor = Some(at.saturating_sub(jump)),
            Input::PageDown => self.cursor = Some((at + jump).min(last)),
            Input::Home => self.cursor = Some(0),
            Input::End => self.cursor = Some(last),
            Input::Toggle => {
                let Some(item) = self.current().cloned() else { return Request::Nothing };
                if item.enabled {
                    self.notice = t("Asked Chilpa to turn the plugin off.");
                    return Request::Disable(item.id);
                }
                self.notice = t("Asking Chilpa what the plugin may do.");
                self.step = Step::Reviewing(item.id.clone());
                return Request::Review(item.id);
            }
            Input::Remove => {
                if let Some(item) = self.current() {
                    self.step = Step::ConfirmRemove(item.id.clone());
                }
            }
            Input::Yes | Input::No => {}
        }
        Request::Nothing
    }

    /// The first line of the page: how many plugins and how many are on.
    pub fn summary(&self) -> String {
        let on = self.items.iter().filter(|i| i.enabled).count().to_string();
        t_args("{} installed, {} on", &[&self.count().to_string(), &on])
    }

    /// The lines that fit in `height`, and the index of the cursor row among them.
    pub fn lines(&mut self, height: usize) -> (Vec<Line>, Option<usize>) {
        self.room = height;
        let mut all = Vec::new();
        let mut at = None;
        if self.items.is_empty() {
            all.push(Line::Note(t("No plugin is installed.")));
        }
        for (n, item) in self.items.iter().enumerate() {
            let selected = self.cursor == Some(n);
            if selected {
                at = Some(all.len());
            }
            let marks = if item.enabled { t("on") } else { t("off") };
            let mut row = format!("{} {}", item.name, item.version);
            if !item.problem.is_empty() {
                row = format!("{row} · {}", item.problem);
            }
            all.push(Line::Row { selected, text: row, marks });
            if selected {
                self.details(item, &mut all);
            }
        }
        let start = at.map_or(0, |a| a.saturating_sub(height.saturating_sub(1)).max(a.saturating_sub(height / 2)).min(all.len().saturating_sub(height)));
        let end = (start + height).min(all.len());
        (all[start..end].to_vec(), at.map(|a| a - start))
    }

    fn details(&self, item: &Item, all: &mut Vec<Line>) {
        if !item.description.is_empty() {
            all.push(Line::Note(item.description.clone()));
        }
        let (title, list) = match &self.step {
            Step::Allow { permissions, .. } => (t("Turning it on lets it:"), permissions),
            _ => (t("It asks to be allowed to:"), &item.permissions),
        };
        all.push(Line::Heading(title));
        if list.is_empty() {
            all.push(Line::Note(t("nothing")));
        }
        all.extend(list.iter().map(|p| Line::Note(p.clone())));
        match &self.step {
            Step::Allow { .. } => all.push(Line::Heading(t("Allow this and turn it on? y yes, n no"))),
            Step::ConfirmRemove(_) => all.push(Line::Heading(t("Remove this plugin? y yes, n no"))),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
