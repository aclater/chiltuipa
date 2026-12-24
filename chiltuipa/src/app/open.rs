//! Opening what comes from outside: files and folders given on the command line or to `:open`, and
//! music links.
//!
//! Files are read away from the window (`chilpa_api::open_media::read`) and come back through a
//! channel with the next tick; nothing is imported or written. A link is resolved by the facade on
//! its own thread and looked at on each tick until it leads somewhere or fails. The text is checked
//! by `chilpa-open` first.
//!
//! Invariants: a newer request replaces the one in flight (an answer for an older one is dropped);
//! the open media is shown on the page `Screen::OpenMedia`, whose rows are the facade's own.

use super::{route, App, Rows};
use chilpa_api::navigation::Screen;
use chilpa_api::{open_media, Leads};
use chilpa_open::Target;
use serde_json::Value;
use std::sync::mpsc::{channel, Receiver, Sender};

/// What `open.rs` keeps between ticks.
pub(super) struct Opening {
    /// The newest request; an answer carrying another number is old.
    latest: u64,
    tell: Sender<(u64, Result<open_media::OpenedMedia, String>)>,
    told: Receiver<(u64, Result<open_media::OpenedMedia, String>)>,
    /// A link is being resolved.
    link: bool,
}

impl Default for Opening {
    fn default() -> Self {
        let (tell, told) = channel();
        Opening { latest: 0, tell, told, link: false }
    }
}

impl App {
    /// `:open PATH-OR-LINK`.
    pub(super) fn open_typed(&mut self, typed: &str) -> Result<(), String> {
        if typed.is_empty() {
            return Err("open needs a file, a folder or a link, for example :open ~/Music/Album".into());
        }
        let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
        match chilpa_open::parse(typed, home.as_deref()).map_err(|why| why.to_string())? {
            Target::Paths(paths) => self.open_paths(&paths),
            Target::Link(link) => self.open_link(&link),
        }
        Ok(())
    }

    /// Files and folders: read in the background, shown when they are read.
    pub fn open_paths(&mut self, paths: &[std::path::PathBuf]) {
        self.opening.latest += 1;
        self.opening.link = false;
        self.api.close_link();
        let (id, tell, text) = (self.opening.latest, self.opening.tell.clone(), chilpa_open::launch_text(paths));
        self.notice = "Reading what was opened".into();
        let started = std::thread::Builder::new().name("chiltuipa-open".into()).spawn(move || {
            let _ = tell.send((id, open_media::read("launch", &text)));
        });
        if started.is_err() {
            self.notice = "That could not be opened".into();
        }
    }

    pub fn open_link(&mut self, link: &str) {
        self.opening.latest += 1;
        self.api.open_link(link);
        self.opening.link = true;
        self.notice = "Looking for that link".into();
    }

    /// Takes what came back. True when something drawn changed.
    pub(super) fn open_tick(&mut self) -> bool {
        let mut changed = false;
        while let Ok((id, read)) = self.opening.told.try_recv() {
            if id != self.opening.latest {
                continue;
            }
            changed = true;
            match read {
                Ok(media) => {
                    self.notice = match media.tracks.len() {
                        1 => format!("Opened {}, one track", media.title),
                        tracks => format!("Opened {}, {tracks} tracks", media.title),
                    };
                    self.api.open_media(media);
                    self.show_media();
                }
                Err(why) => self.notice = why,
            }
        }
        if self.opening.link {
            changed |= self.link_tick();
        }
        changed
    }

    /// The page of the media open now, read again if it was open already.
    fn show_media(&mut self) {
        let at = route(Screen::OpenMedia, 0, "");
        if self.tabs.current().screen == Screen::OpenMedia {
            self.queue = None;
            let visit = self.tabs.visit();
            self.pages.remove(&visit);
            self.pages.insert(visit, Default::default());
            self.read_page(visit, at);
        } else {
            self.go(at);
        }
    }

    pub(super) fn media_items(&self) -> Rows {
        let (entries, keys) = self.api.media_rows("");
        Rows::Mixed(entries.into_iter().zip(keys).map(|(entry, key)| super::pages::item(entry, key)).collect())
    }

    fn link_tick(&mut self) -> bool {
        let state: Value = serde_json::from_str(&self.api.open_link_state()).unwrap_or_default();
        if state["resolving"].as_bool().unwrap_or(false) {
            return false;
        }
        self.opening.link = false;
        let words = |v: &Value| v.as_str().unwrap_or_default().to_string();
        if !words(&state["error"]).is_empty() {
            self.notice = words(&state["error"]);
            return true;
        }
        let choices = state["choices"].as_array().cloned().unwrap_or_default();
        let lead = if choices.is_empty() {
            if state["playlist"].as_bool().unwrap_or(false) {
                self.notice = "That link is a playlist; the playlist importer is not in the console version".into();
                return true;
            }
            self.api.take_open_link()
        } else {
            let first = &choices[0];
            self.notice = format!("{} places have it; opened the first, {}", choices.len(), words(&first["title"]));
            self.api.choose_open_link(0)
        };
        match lead {
            Some(Leads::Screen("album" | "playlist", id) | Leads::Tab("album" | "playlist", id)) => self.go(route(Screen::Album, id, "")),
            Some(Leads::Artist(name)) => self.go(route(Screen::Artist, 0, &name)),
            Some(Leads::Source(line)) => {
                self.notice = format!("That link leads to {line}, which has no page in the console version");
            }
            _ => self.notice = "Chilpa found nothing at that link".into(),
        }
        true
    }
}
