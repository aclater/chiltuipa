//! The folders page: the folders the library is made of, and the music in
//! them by folder. Chilpa's own catalog and scanner do all of it
//! (`library_folders`, `folder`, `start_scan`, `rescan`, `forget_folder`);
//! this keeps no list of its own and never writes to a music folder.
//!
//! Invariants: while the page is open it takes every key (a Control key, an
//! Alt key and the colon go on, so quitting and the command line work);
//! the cursor is always on a line, and the terminal cursor follows it; taking
//! a folder out of the library needs the same key twice in a row on the same
//! row, and only forgets it (Chilpa deletes nothing); a scan runs in the
//! facade's own thread, so no key waits for it; every failed write is said in
//! the notice line in words, from the facade's own error.

use super::App;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// One line of the page.
#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    /// A folder of the library, as it is shown, with what the facade knows of it.
    Root { path: String, shown: String, tracks: usize, reachable: bool, scanned: bool },
    /// A folder inside one.
    Dir { path: String, name: String, tracks: usize },
    /// A song.
    Song { path: String, title: String },
}

impl Line {
    /// What the line says; the same text is drawn and read out.
    pub fn text(&self, api: &chilpa_api::Chilpa) -> String {
        let count = |n: &usize| api.t("{} tracks").replacen("{}", &n.to_string(), 1);
        match self {
            Line::Root { shown, tracks, reachable, scanned, .. } => {
                let mut text = format!("{shown} · {}", count(tracks));
                if !reachable {
                    text += &format!(" · {}", api.t("Not found on disk"));
                } else if !scanned {
                    text += &format!(" · {}", api.t("Not checked yet"));
                }
                text
            }
            Line::Dir { name, tracks, .. } => format!("{name}/ · {}", count(tracks)),
            Line::Song { title, .. } => title.clone(),
        }
    }
}

/// The open page.
pub struct Folders {
    /// The folder shown; empty for the folders of the library.
    pub dir: String,
    pub lines: Vec<Line>,
    pub cursor: usize,
    /// The first line on screen.
    pub top: usize,
    /// A folder of the library that the next `d` forgets.
    doomed: Option<String>,
}

impl Folders {
    fn step(&mut self, direction: isize, by: usize) {
        let last = self.lines.len().saturating_sub(1) as isize;
        self.cursor = (self.cursor as isize + direction * by as isize).clamp(0, last) as usize;
    }
}

impl App {
    /// Reads the folders of the library and opens the page.
    pub(super) fn open_folders(&mut self) {
        self.menu = None;
        self.sheet = None;
        self.notice.clear();
        self.folders = Some(Folders { dir: String::new(), lines: Vec::new(), cursor: 0, top: 0, doomed: None });
        self.folders_read(String::new(), 0);
    }

    /// The title of the page: the folder shown, or the library's folders.
    pub fn folders_title(&self) -> String {
        match self.folders.as_ref().map(|f| f.dir.as_str()) {
            Some(dir) if !dir.is_empty() => dir.to_string(),
            _ => self.api.t("Library folders"),
        }
    }

    /// Reads `dir` again and puts the cursor on line `cursor`, or the last.
    fn folders_read(&mut self, dir: String, cursor: usize) {
        let lines: Vec<Line> = if dir.is_empty() {
            let known = self.api.reader().map(|r| r.folder("")).unwrap_or_default();
            self.api
                .library_folders()
                .into_iter()
                .map(|f| Line::Root {
                    tracks: known.folders.iter().find(|k| k.path == f.path).map_or(0, |k| k.tracks),
                    shown: f.shown,
                    path: f.path,
                    reachable: f.reachable,
                    scanned: f.last_scan.is_some(),
                })
                .collect()
        } else {
            let view = self.api.reader().map(|r| r.folder(&dir)).unwrap_or_default();
            let dirs = view.folders.into_iter().filter(|f| !f.file).map(|f| Line::Dir { path: f.path, name: f.name, tracks: f.tracks });
            let songs = view.tracks.into_iter().map(|t| Line::Song {
                title: if t.title.is_empty() { t.path.rsplit('/').next().unwrap_or_default().to_string() } else { t.title },
                path: t.path,
            });
            dirs.chain(songs).collect()
        };
        if let Some(page) = self.folders.as_mut() {
            page.cursor = cursor.min(lines.len().saturating_sub(1));
            page.lines = lines;
            page.dir = dir;
            page.doomed = None;
        }
    }

    /// Handles a key while the page is open; true when it was used.
    pub(super) fn folders_key(&mut self, event: &KeyEvent) -> bool {
        let Some(page) = &mut self.folders else { return false };
        if event.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) || event.code == KeyCode::Char(':') {
            return false;
        }
        let mut forget = false;
        match event.code {
            KeyCode::Esc => self.folders = None,
            KeyCode::Left | KeyCode::Backspace => self.folders_up(),
            KeyCode::Down | KeyCode::Char('j') => page.step(1, 1),
            KeyCode::Up | KeyCode::Char('k') => page.step(-1, 1),
            KeyCode::PageDown => page.step(1, 10),
            KeyCode::PageUp => page.step(-1, 10),
            KeyCode::Home => page.cursor = 0,
            KeyCode::End => page.cursor = page.lines.len().saturating_sub(1),
            KeyCode::Enter | KeyCode::Right => self.folders_enter(),
            KeyCode::Char('a') => self.open_command("add "),
            KeyCode::Char('r') => self.folders_rescan(),
            KeyCode::Char('d') | KeyCode::Delete => forget = true,
            _ => {}
        }
        if forget {
            self.folders_forget();
        } else if let Some(page) = &mut self.folders {
            page.doomed = None;
        }
        true
    }

    /// One folder up; from the folders of the library, closes the page.
    fn folders_up(&mut self) {
        let Some(page) = &self.folders else { return };
        if page.dir.is_empty() {
            self.folders = None;
            return;
        }
        let came_from = page.dir.clone();
        let is_root = self.api.library_folders().iter().any(|f| f.path == came_from);
        let parent = std::path::Path::new(&came_from).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        self.folders_read(if is_root { String::new() } else { parent }, 0);
        if let Some(page) = &mut self.folders {
            page.cursor = page.lines.iter().position(|l| matches!(l, Line::Root { path, .. } | Line::Dir { path, .. } if *path == came_from)).unwrap_or(0);
        }
    }

    /// A folder opens; a song plays from there on, with the songs after it.
    fn folders_enter(&mut self) {
        let Some(page) = &self.folders else { return };
        match page.lines.get(page.cursor).cloned() {
            Some(Line::Root { path, .. } | Line::Dir { path, .. }) => self.folders_read(path, 0),
            Some(Line::Song { path, .. }) => {
                let paths: Vec<String> = page.lines.iter().filter_map(|l| if let Line::Song { path, .. } = l { Some(path.clone()) } else { None }).collect();
                let start = paths.iter().position(|p| *p == path).unwrap_or(0);
                self.folders_play(&paths, start);
            }
            None => {}
        }
    }

    /// Reads every folder of the library again, in Chilpa's scanner.
    fn folders_rescan(&mut self) {
        self.notice = if self.api.rescan() { self.api.t("Rescan") } else { self.scan_failure() };
    }

    /// The first `d` on a folder of the library asks; the second forgets it.
    fn folders_forget(&mut self) {
        let Some(page) = &mut self.folders else { return };
        let Some(Line::Root { path, shown, .. }) = page.lines.get(page.cursor).cloned() else {
            self.notice = self.api.t("Library folders");
            return;
        };
        if page.doomed.as_deref() != Some(path.as_str()) {
            page.doomed = Some(path);
            self.notice = format!("{}: {shown} d", self.api.t("Remove from library…"));
            return;
        }
        let at = page.cursor;
        let done = self.api.forget_folder(&path);
        self.folders_read(String::new(), at);
        self.notice = if done { format!("{}: {shown}", self.api.t("Remove from library")) } else { self.scan_failure() };
    }

    /// The facade's own words for why a scan or a removal did not happen.
    fn scan_failure(&mut self) -> String {
        let status = self.api.scan_status().error.clone();
        if status.is_empty() { self.api.now_playing().error.clone() } else { status }
    }

    /// Reads the page again when a scan has changed what the library holds;
    /// true when the page changed.
    pub(super) fn folders_tick(&mut self) -> bool {
        let Some(page) = &self.folders else { return false };
        if self.api.scan_revision() == self.folders_seen {
            return false;
        }
        self.folders_seen = self.api.scan_revision();
        let (dir, cursor) = (page.dir.clone(), page.cursor);
        self.folders_read(dir, cursor);
        true
    }

    /// `:folders`.
    pub(super) fn folders_command(&mut self, word: &str, rest: &str) -> Option<Result<(), String>> {
        if word == "folders" && rest.is_empty() {
            self.open_folders();
            return Some(Ok(()));
        }
        None
    }
}

impl App {
    /// The one place this page starts playback: the songs of the folder, from `start`.
    fn folders_play(&mut self, paths: &[String], start: usize) {
        self.api.play_from(paths, start);
    }
}

impl App {
    /// T opens the page. It is asked before the facade's table, as the keys of the queue page are,
    /// because Chilpa's vi keymap reads Shift+T as part of a chord; with a menu or the keys sheet
    /// open the key is left alone.
    pub(super) fn folders_open_key(&mut self, event: &KeyEvent) -> bool {
        let shifted = event.modifiers.is_empty() || event.modifiers == KeyModifiers::SHIFT;
        let letter = matches!(event.code, KeyCode::Char('T')) || (event.code == KeyCode::Char('t') && event.modifiers == KeyModifiers::SHIFT);
        if !letter || !shifted || self.menu.is_some() || self.sheet.is_some() || self.pending_z {
            return false;
        }
        self.open_folders();
        true
    }
}
