//! Where the music is made: by the window's own facade, or by a player process the window is a
//! client of. Every call in `app/` that plays, queues, steers the transport or reads the queue
//! goes through the methods of `App` in this file and nowhere else.
//!
//! Invariants: with `Own` each method is exactly the facade call it replaces; the guard in
//! `tests/playback_guard.rs` fails when another file of `app/` or `ui.rs` calls one of those
//! facade methods itself.

use super::state::{Item, Page, Rows};
use super::App;
use chilpa_api::{Leads, Repeat, TrackEntry};
use super::remote::Remote;
use crate::player::client::RemotePlayer;
use chilpa_remote::Cmd;
use serde_json::Value;

/// Who makes the sound.
pub enum Playback {
    /// This window's own facade, as before the player existed.
    Own,
    /// A player process makes the sound; the window's own facade never plays.
    Remote(Box<Remote>),
}

impl Playback {
    pub fn remote(player: RemotePlayer) -> Playback {
        Playback::Remote(Box::new(Remote::new(player)))
    }
}

impl App {
    pub fn play_from(&mut self, paths: &[String], start: usize) {
        if self.is_remote() {
            self.remote_play(paths, start);
            return;
        }
        self.api.play_from(paths, start);
    }

    /// Plays these songs from the first as a list of their own; what the blacklist hides is left out (a theme of `--play`).
    pub fn play_paths(&mut self, paths: &[String]) {
        if self.is_remote() {
            self.remote_play(paths, 0);
            return;
        }
        self.api.play_list(paths, false);
    }

    pub fn enqueue_here(&mut self, paths: &[String]) {
        if self.is_remote() {
            self.remote_add(paths, chilpa_remote::At::Later);
            return;
        }
        self.api.enqueue_here(paths);
    }

    pub fn play_next_here(&mut self, paths: &[String]) {
        if self.is_remote() {
            self.remote_add(paths, chilpa_remote::At::Next);
            return;
        }
        self.api.play_next_here(paths);
    }

    pub fn play_later_here(&mut self, paths: &[String]) {
        if self.is_remote() {
            self.remote_add(paths, chilpa_remote::At::Later);
            return;
        }
        self.api.play_later_here(paths, "");
    }

    /// An action of a queue row (by its key), as `play` or the listen menu's own.
    pub fn row_action(&mut self, key: &str, act: &str) -> bool {
        if self.is_remote() {
            self.remote_row(key, act);
            return true;
        }
        self.api.listen_row_action(key, act, "")
    }

    /// The queue page's commands: `next`, `previous`, `clear`, `saveNamed`, `play`.
    pub fn queue_order(&mut self, action: &str, target: &str, text: &str) {
        if self.is_remote() {
            let (cmd, from) = (action, self.current_item());
            match (cmd, from) {
                ("play", _) => self.tell(vec![Cmd::Play]),
                ("next", Some(from)) => self.tell(vec![Cmd::Next { from }]),
                ("previous", Some(from)) => self.tell(vec![Cmd::Previous { from }]),
                ("clear", _) if target.is_empty() => self.tell(vec![Cmd::Clear]),
                ("saveNamed", _) if !text.trim().is_empty() => self.tell(vec![Cmd::SaveQueue { name: text.trim().to_string() }]),
                ("next" | "previous", None) => {}
                _ => self.not_yet(),
            }
            return;
        }
        self.api.listen_command(action, target, text);
    }

    pub fn set_paused(&mut self, paused: bool) {
        if self.is_remote() {
            self.tell(vec![if paused { Cmd::Pause } else { Cmd::Play }]);
            return;
        }
        self.api.set_paused(paused);
    }

    /// Pause or play. The player decides which: this window's picture of it may be a moment old, and
    /// two quick presses must not both mean the same.
    pub fn toggle(&mut self) {
        if self.is_remote() {
            self.tell(vec![Cmd::Toggle]);
            return;
        }
        self.api.set_paused(self.now.playing && !self.now.paused);
    }

    /// The place and the length of what plays, in seconds.
    pub fn place(&self) -> (f64, f64) {
        if let Playback::Remote(r) = &self.playback {
            return (r.player.position() as f64 / 1000.0, self.now.total);
        }
        let now = self.api.now_playing();
        (now.seconds, now.total_seconds)
    }

    pub fn seek(&mut self, seconds: f64) {
        if self.is_remote() {
            if let Some(item) = self.current_item() {
                self.tell(vec![Cmd::Seek { item, to_ms: (seconds.max(0.0) * 1000.0) as u64 }]);
            }
            return;
        }
        self.api.seek(seconds);
    }

    pub fn next(&mut self) {
        if self.is_remote() {
            if let Some(from) = self.current_item() {
                self.tell(vec![Cmd::Next { from }]);
            }
            return;
        }
        self.api.next_track();
    }

    pub fn previous(&mut self) {
        if self.is_remote() {
            if let Some(from) = self.current_item() {
                self.tell(vec![Cmd::Previous { from }]);
            }
            return;
        }
        let (device, exact) = self.api.chosen_output();
        self.api.back_pressed(&device, exact);
    }

    pub fn set_shuffle(&mut self, on: bool) {
        if self.is_remote() {
            self.tell(vec![Cmd::Shuffle { on }]);
            return;
        }
        self.api.set_shuffle(on);
        self.shuffle = self.api.shuffle();
    }

    pub fn set_repeat(&mut self, mode: Repeat) {
        if self.is_remote() {
            self.tell(vec![Cmd::Repeat { mode: App::remote_repeat(mode) }]);
            return;
        }
        self.api.set_repeat(mode);
        self.repeat = self.api.repeat();
    }

    pub fn set_volume_to(&mut self, percent: u8) {
        if self.is_remote() {
            self.tell(vec![Cmd::SetVolume { volume: chilpa_remote::convert::volume_to_wire(percent) }]);
            return;
        }
        self.api.set_player_volume(percent);
        self.volume = self.api.player_volume();
    }

    pub fn set_muted(&mut self, muted: bool) {
        if self.is_remote() {
            self.tell(vec![Cmd::Mute { on: muted }]);
            return;
        }
        self.api.set_player_muted(muted);
        self.volume = self.api.player_volume();
    }

    pub fn sleep_in(&mut self, minutes: i32) {
        if self.is_remote() {
            self.tell(vec![Cmd::Sleep { minutes: u32::try_from(minutes).unwrap_or(0) }]);
            return;
        }
        self.api.sleep_in_minutes(minutes);
        self.notice = self.api.sleep_left();
    }

    /// The facade's own sleep timer. A player's timer is set with `sleep_in`, never here.
    pub fn set_sleep_timer(&mut self, left: Option<std::time::Duration>) {
        if !self.is_remote() {
            self.api.set_sleep_timer(left);
        }
    }

    /// Stops the music, as the stop key does.
    pub fn stop_playing(&mut self) {
        if self.is_remote() {
            self.tell(vec![Cmd::Stop]);
            return;
        }
        self.api.stop();
    }

    /// The A-B loop: a mark. Not in a player yet.
    pub fn loop_mark(&mut self) {
        if !self.is_remote() {
            self.api.ab_mark();
        }
    }

    /// The A-B loop: take it away.
    pub fn loop_clear(&mut self) {
        if !self.is_remote() {
            self.api.ab_clear();
        }
    }

    /// A hit of the search page by its place.
    pub fn play_hit(&mut self, at: usize) {
        if self.is_remote() {
            match self.remote_found(at) {
                Some(path) => self.remote_play(&[path], 0),
                None => self.not_yet(),
            }
            return;
        }
        let (device, exact) = self.api.chosen_output();
        self.api.play_hit(at, &device, exact);
    }

    /// What a result of a source leads to; `play` plays a song.
    pub fn act_on_found(&mut self, row: chilpa_api::FoundRow, act: &str) -> Leads {
        // Opening a record or a playlist of a source makes no sound: its page is the window's own, and a song of it
        // goes to the player when it is chosen there. Only a song played from here is the player's to start.
        if self.is_remote() && act != "open" {
            let _ = row;
            self.not_yet();
            return Leads::Nowhere;
        }
        self.api.act_on_found(&[row], 0, act)
    }

    /// The menu of a queue row.
    pub fn row_menu(&mut self, key: &str) -> Vec<Value> {
        if self.is_remote() {
            let _ = key;
            return self.remote_menu();
        }
        self.api.listen_menu(key)
    }

    /// The favorite key for what plays: whether the mark was kept, and whether the song was a favorite before.
    /// In a window of a player the song is the player's, found by its library id: the window's own facade plays nothing.
    pub fn like_playing_now(&mut self) -> (bool, bool) {
        if self.is_remote() {
            let Some(id) = self.playing_id("") else { return (false, false) };
            let was = self.api.marks().is_some_and(|marks| marks.favorite("track", &id.to_string()));
            return (self.api.set_favorite("track", &id.to_string(), !was), was);
        }
        let id = self.api.playing_track_id();
        let was = id != 0 && self.api.marks().is_some_and(|marks| marks.favorite("track", &id.to_string()));
        (self.api.like_playing(), was)
    }

    /// Chilpa's infinite play: more songs like the last one come in when the queue runs out. Chilpa chooses
    /// them, keeps the switch in its settings and leaves out what its blacklist hides. The player has no command for
    /// it yet: a window says so and changes nothing, not even its own facade's setting.
    pub fn set_infinite(&mut self, on: bool) -> bool {
        if self.is_remote() {
            self.not_yet();
            return false;
        }
        self.api.set_infinite(on);
        true
    }

    /// Whether infinite play is on here (never in a window of a player: that switch is not its own).
    pub fn infinite_on(&self) -> bool {
        !self.is_remote() && self.api.infinite()
    }

    /// The library id of the track that plays, when the library has it.
    pub fn playing_id(&mut self, path: &str) -> Option<i64> {
        if self.is_remote() {
            let _ = path;
            let super::Playback::Remote(r) = &self.playback else { return None };
            let model = r.player.model();
            return model.current.and_then(|id| model.queue.iter().find(|q| q.id == id)).map(|q| q.track).filter(|t| *t < chilpa_remote::state::INTERNED_FROM && *t > 0).map(|t| t as i64);
        }
        self.api.queue_rows().into_iter().find(|row| row.path == path).map(|row| row.id).filter(|id| *id != 0)
    }

    /// The record of the track that plays (0: none).
    pub fn playing_album(&self) -> i64 {
        if let Playback::Remote(r) = &self.playback {
            return r.current_album();
        }
        self.api.now_playing().album_id
    }

    /// Plays a playlist of the library from its start; how many songs went (0: it has nothing to play).
    pub fn play_saved(&mut self, id: i64, paths: &[String]) -> usize {
        if self.is_remote() {
            self.remote_play(paths, 0);
            return paths.len();
        }
        let (device, exact) = self.api.chosen_output();
        self.api.play_saved_playlist(id, &device, exact).len()
    }

    /// Moves a queue row to where the row `target` stands. False when the queue would not have it.
    pub fn move_row(&mut self, key: &str, target: &str) -> bool {
        if self.is_remote() {
            return self.remote_move(key, target);
        }
        self.api.listen_row_action(key, "move", target)
    }

    /// Takes a row out of the queue. False when the queue would not let it go.
    pub fn remove_row(&mut self, key: &str) -> bool {
        if self.is_remote() {
            return key.parse().is_ok_and(|id| self.ask_player(vec![Cmd::Remove { ids: vec![id] }]));
        }
        self.api.listen_row_action(key, "remove", "")
    }

    /// Puts one track in the open queue without starting it: at the end, or in a window of a player right after the
    /// entry `after` (its key). False when it could not be sent.
    pub fn add_row(&mut self, row: &chilpa_api::TrackRow, after: Option<&str>) -> bool {
        let path = row.path.as_str();
        if self.is_remote() {
            // A library song goes by its number; a song the library does not have is only the player's to name.
            let reference = if row.id > 0 {
                row.id.to_string()
            } else if path.starts_with("player:") {
                return false;
            } else {
                format!("path:{path}")
            };
            let at = match after.and_then(|id| id.parse().ok()) {
                Some(id) => chilpa_remote::At::After { id },
                None => chilpa_remote::At::Next,
            };
            return self.ask_player(vec![Cmd::Enqueue { tracks: vec![reference], at }]);
        }

        let id = self.api.listen_selected();
        self.api.listen_add(id, &[path.to_string()]);
        true
    }

    /// Files and folders opened with `:open`: a window that plays by itself takes them as its own queue (true: show
    /// them); a window of a player has them played by the player, as files outside its library, and shows nothing.
    pub(super) fn play_opened(&mut self, media: chilpa_api::open_media::OpenedMedia) -> bool {
        if self.is_remote() {
            let paths: Vec<String> = media.tracks.iter().map(|t| t.path.clone()).collect();
            self.remote_play(&paths, 0);
            return false;
        }
        self.api.open_media(media);
        true
    }

    /// The output chosen on the outputs page: the player is asked, and this window's own facade follows so that the page shows it.
    pub(super) fn choose_output(&mut self, id: &str) {
        if self.is_remote() {
            self.tell(vec![Cmd::SetOutput { id: id.to_string() }]);
        }
        self.api.use_output_as_chosen(id);
    }

    /// The output the player says it uses becomes the one this window's own facade has chosen, so that the outputs page and
    /// the settings page show the player's and not the window's own (the facade of a window plays nothing).
    pub(super) fn follow_player_output(&mut self, id: &str) {
        let Playback::Remote(r) = &mut self.playback else { return };
        if r.output_followed == id {
            return;
        }
        r.output_followed = id.to_string();
        if self.api.chosen_output().0 != id {
            self.api.use_output_as_chosen(id);
            self.outputs_seen = u64::MAX;
        }
    }

    /// A setting of the player and its output; false when it is not one.
    pub fn player_setting(&mut self, key: &str, value: &str) -> bool {
        if self.is_remote() {
            // The player's settings go to the player, and to this window's own facade too so that the settings page
            // shows them; never `keepQueue` here: switching it off deletes the session files the player keeps.
            if crate::player::engine::is_player_setting(key) {
                self.tell(vec![Cmd::Set { key: key.to_string(), value: value.to_string() }]);
                if key != "playback.keepQueue" {
                    crate::player::engine::apply_setting(&mut self.api, key, value);
                }
                if crate::player::engine::mirrored_by_adjust(key) {
                    self.api.adjust(key, value);
                }
                return true;
            }
        }
        crate::player::engine::apply_setting(&mut self.api, key, value)
    }

    /// Reads the queue page.
    pub(super) fn read_queue(&mut self) {
        if self.is_remote() {
            return self.remote_read_queue();
        }
        let (rows, keys) = self.api.listen_rows(self.api.listen_selected(), "", true);
        let items: Vec<Item> = rows.into_iter().zip(keys).map(|(entry, key)| item(entry, key)).collect();
        let playing = self.api.listen_playing_key();
        self.show_queue(items, &playing);
    }

    pub(super) fn show_queue(&mut self, items: Vec<Item>, playing: &str) {
        let first = self.queue.is_none();
        if first {
            self.leave_page();
        }
        let page = self.queue.get_or_insert_with(Page::default);
        if first {
            page.cursor = items.iter().position(|i| matches!(i, Item::Track { key, .. } if key == playing)).unwrap_or(0);
        }
        page.cursor = page.cursor.min(items.len().saturating_sub(1));
        page.rows = Rows::Mixed(items);
        page.settle(1);
    }
}

pub(super) fn item(entry: TrackEntry, key: String) -> Item {
    match entry {
        TrackEntry::Header(header) => Item::Heading([header.label, header.meta].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")),
        TrackEntry::Track(row) => Item::Track { row, key },
    }
}
