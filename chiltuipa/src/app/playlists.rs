//! Playlists: the list of them, one open, playing it, adding the selected
//! track or record, making one and deleting one.
//!
//! The decisions (names, command words, the picker, the question before a
//! delete) are in `chilpa-playlists`; this file reads and writes the
//! playlists through `chilpa-api` (Chilpa's own storage, no format of ours)
//! and keeps the window's state for them.
//!
//! Invariants: nothing is written to a music file; only playlists the facade
//! says are writable are changed, and a refusal is said in words; a delete
//! asks once and only `y` answers yes; the list of playlists shows the
//! library's own playlists (a source's own, which Chilpa keeps by name and
//! opens through its plugin, are not listed yet); while the picker or the
//! question is open every key but the ones that quit goes to it; a yes counts
//! only after the question was drawn (`may_answer`).

use super::{App, Item, Rows};
use chilpa_api::navigation::{Route, Screen};
use chilpa_playlists::{parse, Choice, Command, CommandError, Confirm, NameError, PickError, Picker, Target};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

impl App {
    /// The playlist words of the command line. `None` when the line is not about playlists.
    pub(super) fn playlist_command(&mut self, typed: &str) -> Option<Result<(), String>> {
        let command = match parse(typed) {
            Ok(Some(command)) => command,
            Ok(None) => return None,
            Err(why) => return Some(Err(self.command_wrong(&why))),
        };
        Some(match command {
            Command::List => {
                self.go(Route::of(Screen::PlaylistManager));
                Ok(())
            }
            Command::New(name) => self.make_playlist(&name).map(|_| ()),
            Command::Add(text) => self.pick_playlist_with(&text),
            Command::Play => self.play_playlist(),
            Command::Delete => self.ask_delete(),
        })
    }

    // --- what went wrong, each text in its own call so that Chilpa's extractor finds it ---

    fn name_wrong(&self, why: &NameError) -> String {
        match why {
            NameError::Empty => self.api.t("A playlist needs a name"),
            NameError::TooLong => self.api.t("That playlist name is too long"),
            NameError::Control => self.api.t("A playlist name cannot hold control characters"),
        }
    }

    fn command_wrong(&self, why: &CommandError) -> String {
        match why {
            CommandError::Name(why) => self.name_wrong(why),
            CommandError::Unknown => self.api.t("playlist: new NAME, add, play, delete, or playlists to list them"),
            CommandError::NoArgument => self.api.t("That playlist word takes no argument"),
        }
    }

    fn pick_wrong(&self, why: &PickError) -> String {
        match why {
            PickError::NoRow => self.api.t("No playlist matches; type a name to make one"),
            PickError::NotAccepted(_) => self.api.t("That playlist cannot take these tracks"),
            PickError::Name(why) => self.name_wrong(why),
        }
    }

    // --- reading ------------------------------------------------------------

    /// The rows of the list of playlists, by name.
    pub(super) fn playlist_list_items(&mut self) -> Vec<Item> {
        let mut lists: Vec<_> = self.api.cached_playlists().into_iter().filter(|p| p.id >= 0).collect();
        lists.sort_by_key(|p| (p.name.to_lowercase(), p.id));
        lists
            .into_iter()
            .map(|p| {
                let mut detail = self.api.tf("{} track", "{} tracks", p.track_count as i64, &strs(&counted(p.track_count, &[])));
                if !p.writable {
                    detail = format!("{detail} · {}", self.api.t("read only"));
                }
                Item::Playlist { id: p.id, name: p.name, detail }
            })
            .collect()
    }

    /// The rows of one playlist: a heading and its tracks in its order.
    pub(super) fn playlist_track_items(&mut self, id: i64) -> Rows {
        let Some(playlist) = self.api.playlist(id) else {
            return Rows::Failed(self.api.t("That playlist is gone"));
        };
        let rows = self.api.playlist_rows(id);
        let mut items = vec![Item::Heading(format!("{} · {}", playlist.name, self.api.tf("{} track", "{} tracks", rows.len() as i64, &strs(&counted(rows.len(), &[])))))];
        items.extend(rows.into_iter().map(|row| Item::Track { row, key: String::new() }));
        Rows::Mixed(items)
    }

    /// The playlist the cursor is on, or the one that is open: its id and name.
    fn selected_playlist(&mut self) -> Option<(i64, String)> {
        let at = self.tabs.current();
        if self.queue.is_none() && at.screen == Screen::Playlist {
            return self.api.playlist(at.id).map(|p| (p.id, p.name));
        }
        let cursor = self.page().cursor;
        match self.item(cursor) {
            Some(Item::Playlist { id, name, .. }) if self.queue.is_none() => Some((id, name)),
            _ => None,
        }
    }

    // --- play, make, delete -------------------------------------------------

    fn play_playlist(&mut self) -> Result<(), String> {
        let Some((id, name)) = self.selected_playlist() else {
            return Err(self.api.t("Open a playlist, or put the cursor on one, to play it"));
        };
        let (device, exact) = self.api.chosen_output();
        if self.api.play_saved_playlist(id, &device, exact).is_empty() {
            return Err(self.api.tf("{} has nothing to play", "{} has nothing to play", 1, &[&name]));
        }
        self.notice = self.api.tf("Playing {}", "Playing {}", 1, &[&name]);
        Ok(())
    }

    /// Makes an empty playlist. Returns its id.
    fn make_playlist(&mut self, name: &str) -> Result<i64, String> {
        let Some(id) = self.api.create_playlist(name) else {
            return Err(self.api.t("The playlist was not made"));
        };
        self.notice = self.api.tf("Made the playlist {}", "Made the playlist {}", 1, &[name]);
        self.refresh_playlists(Some(id));
        Ok(id)
    }

    /// Reads the open page again when it is the list of playlists or one of them, and puts the
    /// cursor on `focus` when it is on the list.
    fn refresh_playlists(&mut self, focus: Option<i64>) {
        let at = self.tabs.current();
        if !matches!(at.screen, Screen::PlaylistManager | Screen::Playlist) {
            return;
        }
        self.reload();
        if let Some(id) = focus {
            let page = self.page();
            if let Rows::Mixed(items) = &page.rows {
                if let Some(at) = items.iter().position(|i| matches!(i, Item::Playlist { id: found, .. } if *found == id)) {
                    page.move_to(at, 1);
                }
            }
        }
    }

    /// Asks once before deleting the playlist that is open or under the cursor.
    fn ask_delete(&mut self) -> Result<(), String> {
        let Some((id, name)) = self.selected_playlist() else {
            return Err(self.api.t("Open a playlist, or put the cursor on one, to delete it"));
        };
        if !self.api.playlist(id).is_some_and(|p| p.writable) {
            return Err(self.api.tf("{} belongs to its source and cannot be deleted here", "{} belongs to its source and cannot be deleted here", 1, &[&name]));
        }
        self.leave_page();
        self.confirm = Some(Confirm::new(id, &name));
        Ok(())
    }

    /// Whether the chooser of a playlist or the question before a delete is open: its own keys answer it, not the mouse.
    pub fn playlist_asks(&self) -> bool {
        self.picker.is_some() || self.confirm.is_some()
    }

    /// The key `D` on a playlist.
    pub(super) fn delete_key(&mut self) {
        if let Err(why) = self.ask_delete() {
            self.notice = why;
        }
    }

    /// The key `c` on the list of playlists: the command line with the word that makes one.
    pub(super) fn new_playlist_key(&mut self) {
        if self.queue.is_none() && self.tabs.current().screen == Screen::PlaylistManager {
            self.open_command("playlist new ");
        }
    }

    pub(super) fn confirm_key(&mut self, event: KeyEvent) {
        let Some(ask) = self.confirm.clone() else { return };
        if !self.may_answer(&event) {
            return;
        }
        let answer = match event.code {
            KeyCode::Esc => chilpa_playlists::confirm::Answer::No,
            KeyCode::Char(c) if !event.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) => ask.answer(c),
            _ => chilpa_playlists::confirm::Answer::Open,
        };
        match answer {
            chilpa_playlists::confirm::Answer::Open => {}
            chilpa_playlists::confirm::Answer::No => {
                self.confirm = None;
                self.notice = self.api.tf("Kept {}", "Kept {}", 1, &[&ask.name]);
            }
            chilpa_playlists::confirm::Answer::Yes => {
                self.confirm = None;
                // A playlist of Chilpa's own is deleted at once; a server's or a source's is sent and
                // goes when the other side answers, so it is still there right after.
                let local = ask.id >= 0 && self.api.playlist(ask.id).is_some_and(|p| p.source.is_empty());
                self.api.delete_playlist(ask.id);
                if !local {
                    self.notice = self.api.tf("Asked to delete {}", "Asked to delete {}", 1, &[&ask.name]);
                    self.pages.clear();
                    self.load();
                    return;
                }
                if self.api.playlist(ask.id).is_some() {
                    // The facade did not remove it: say so, and leave the page as it is.
                    self.notice = self.api.tf("The playlist could not be deleted", "The playlist could not be deleted", 1, &[]);
                    return;
                }
                // A tab that was on it goes back to where it came from.
                self.tabs.forget(&Route { screen: Screen::Playlist, id: ask.id, key: String::new() });
                self.pages.clear();
                self.load();
                self.notice = self.api.tf("Deleted the playlist {}", "Deleted the playlist {}", 1, &[&ask.name]);
            }
        }
    }

    // --- adding -------------------------------------------------------------

    /// The library ids of what is under the cursor: a track, or the best edition of a record.
    pub(super) fn chosen_ids(&mut self) -> Vec<i64> {
        let cursor = self.page().cursor;
        match self.item(cursor) {
            Some(Item::Track { row, .. } | Item::Pick { row, .. }) => vec![row.id],
            Some(Item::Album(album)) => self.editions_of(album.id).into_iter().next().map(|(_, _, rows)| rows.into_iter().map(|r| r.id).collect()).unwrap_or_default(),
            Some(Item::Edition { album_id, part, .. }) => {
                let all = self.editions_of(album_id);
                all.into_iter().find(|(id, p, _)| *id == album_id && *p == part).map(|(_, _, rows)| rows.into_iter().map(|r| r.id).collect()).unwrap_or_default()
            }
            _ => Vec::new(),
        }
    }

    /// The key `P`, and "Add to playlist" in the menu of a track.
    pub(super) fn pick_playlist(&mut self) {
        if let Err(why) = self.pick_playlist_with("") {
            self.notice = why;
        }
    }

    fn pick_playlist_with(&mut self, text: &str) -> Result<(), String> {
        let ids = self.chosen_ids();
        if ids.is_empty() {
            return Err(self.api.t("Put the cursor on a track or a record to add it to a playlist"));
        }
        self.pick_playlist_for(ids, text);
        Ok(())
    }

    /// The choice of a playlist for these songs, in this order, with a name already typed.
    pub(super) fn pick_playlist_for(&mut self, ids: Vec<i64>, name: &str) {
        let targets: Vec<Target> = self
            .api
            .playlist_targets(&ids, "")
            .into_iter()
            .filter(|t| t.playlist.id >= 0)
            .map(|t| Target { id: t.playlist.id, name: t.playlist.name, present: t.exact, accepts: t.accepts })
            .collect();
        self.leave_page();
        self.menu = None;
        self.picker = Some((Picker::new(targets, name), ids));
    }

    pub(super) fn picker_key(&mut self, event: KeyEvent) {
        let Some((picker, _)) = &mut self.picker else { return };
        match event.code {
            // A held Enter, which may be the one that opened the choice, chooses nothing.
            KeyCode::Enter if event.kind != KeyEventKind::Press => {}
            KeyCode::Esc => self.picker = None,
            KeyCode::Up => picker.up(),
            KeyCode::Down => picker.down(),
            KeyCode::Backspace => picker.pop(),
            KeyCode::Enter => self.pick_chosen(),
            KeyCode::Char(c) if !event.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) => picker.push(c),
            _ => {}
        }
    }

    pub fn picker_paste(&mut self, text: &str) {
        if let Some((picker, _)) = &mut self.picker {
            text.chars().for_each(|c| picker.push(c));
        }
    }

    fn pick_chosen(&mut self) {
        let Some((picker, ids)) = &self.picker else { return };
        let ids = ids.clone();
        match picker.choice() {
            Err(why) => self.notice = self.pick_wrong(&why),
            Ok(choice) => {
                self.picker = None;
                let target = match choice {
                    Choice::Existing(id) => Some(id),
                    Choice::New(name) => match self.make_playlist(&name) {
                        Ok(id) => Some(id),
                        Err(why) => {
                            self.notice = why;
                            None
                        }
                    },
                };
                if let Some(id) = target {
                    self.add_to(id, &ids);
                }
            }
        }
    }

    fn add_to(&mut self, id: i64, ids: &[i64]) {
        let (name, source) = self.api.playlist(id).map(|p| (p.name, p.source)).unwrap_or_default();
        let result = self.api.add_track_ids_to_playlist(id, ids);
        self.notice = if result.rejected {
            self.api.tf("{} cannot take these tracks", "{} cannot take these tracks", 1, &[&name])
        } else if !source.is_empty() {
            // The other side answers later: nothing is there yet, so nothing is claimed.
            self.api.tf("Asked to add {} track to {}", "Asked to add {} tracks to {}", ids.len() as i64, &strs(&counted(ids.len(), &[&name])))
        } else if result.added == 0 && result.exact == 0 {
            self.api.tf("Nothing was added to {}: it has tracks like these", "Nothing was added to {}: it has tracks like these", 1, &[&name])
        } else if result.added == 0 {
            self.api.tf("{} track is already in {}", "{} tracks are already in {}", ids.len() as i64, &strs(&counted(ids.len(), &[&name])))
        } else {
            let said = self.api.tf("Added {} track to {}", "Added {} tracks to {}", result.added as i64, &strs(&counted(result.added, &[&name])));
            match ids.len() - result.added.min(ids.len()) {
                0 => said,
                left => format!("{said}; {}", self.api.tf("{} was already there", "{} were already there", left as i64, &strs(&counted(left, &[])))),
            }
        };
        self.refresh_playlists(None);
    }
}

/// The holes of a counted message: the count first, then the rest, as the strings `tf` wants.
fn counted(n: usize, rest: &[&str]) -> Vec<String> {
    let mut all = vec![n.to_string()];
    all.extend(rest.iter().map(|r| (*r).to_string()));
    all
}

fn strs(all: &[String]) -> Vec<&str> {
    all.iter().map(String::as_str).collect()
}
