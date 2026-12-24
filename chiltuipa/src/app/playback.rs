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
use serde_json::Value;

/// Who makes the sound.
pub enum Playback {
    /// This window's own facade, as before the player existed.
    Own,
}

impl App {
    pub fn play_from(&mut self, paths: &[String], start: usize) {
        self.api.play_from(paths, start);
    }

    pub fn enqueue_here(&mut self, paths: &[String]) {
        self.api.enqueue_here(paths);
    }

    pub fn play_next_here(&mut self, paths: &[String]) {
        self.api.play_next_here(paths);
    }

    pub fn play_later_here(&mut self, paths: &[String]) {
        self.api.play_later_here(paths, "");
    }

    /// An action of a queue row (by its key), as `play` or the listen menu's own.
    pub fn row_action(&mut self, key: &str, act: &str) {
        self.api.listen_row_action(key, act, "");
    }

    /// The queue page's commands: `next`, `previous`, `clear`, `saveNamed`, `play`.
    pub fn queue_command(&mut self, action: &str, target: &str, text: &str) {
        self.api.listen_command(action, target, text);
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.api.set_paused(paused);
    }

    /// The place and the length of what plays, in seconds.
    pub fn place(&self) -> (f64, f64) {
        let now = self.api.now_playing();
        (now.seconds, now.total_seconds)
    }

    pub fn seek(&mut self, seconds: f64) {
        self.api.seek(seconds);
    }

    pub fn next(&mut self) {
        self.api.next_track();
    }

    pub fn previous(&mut self) {
        let (device, exact) = self.api.chosen_output();
        self.api.back_pressed(&device, exact);
    }

    pub fn set_shuffle(&mut self, on: bool) {
        self.api.set_shuffle(on);
        self.shuffle = self.api.shuffle();
    }

    pub fn set_repeat(&mut self, mode: Repeat) {
        self.api.set_repeat(mode);
        self.repeat = self.api.repeat();
    }

    pub fn set_volume_to(&mut self, percent: u8) {
        self.api.set_player_volume(percent);
        self.volume = self.api.player_volume();
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.api.set_player_muted(muted);
        self.volume = self.api.player_volume();
    }

    pub fn sleep_in(&mut self, minutes: i32) {
        self.api.sleep_in_minutes(minutes);
        self.notice = self.api.sleep_left();
    }

    /// A hit of the search page by its place.
    pub fn play_hit(&mut self, at: usize) {
        let (device, exact) = self.api.chosen_output();
        self.api.play_hit(at, &device, exact);
    }

    /// What a result of a source leads to; `play` plays a song.
    pub fn act_on_found(&mut self, row: chilpa_api::FoundRow, act: &str) -> Leads {
        self.api.act_on_found(&[row], 0, act)
    }

    /// The menu of a queue row.
    pub fn row_menu(&mut self, key: &str) -> Vec<Value> {
        self.api.listen_menu(key)
    }

    /// The library id of the track that plays, when the library has it.
    pub fn playing_id(&mut self, path: &str) -> Option<i64> {
        self.api.queue_rows().into_iter().find(|row| row.path == path).map(|row| row.id).filter(|id| *id != 0)
    }

    /// The record of the track that plays (0: none).
    pub fn playing_album(&self) -> i64 {
        self.api.now_playing().album_id
    }

    /// A setting of the player and its output; false when it is not one.
    pub fn player_setting(&mut self, key: &str, value: &str) -> bool {
        let (api, on) = (&mut self.api, value == "true");
        match key {
            "audio.backend" => {
                if let Some(first) = api.stack_outputs(value).into_iter().next() {
                    api.use_output_as_chosen(&first.id);
                }
            }
            "audio.device" => api.use_output_as_chosen(value),
            "audio.alsaPlugin" => api.set_alsa_plugin(value),
            "audio.dsdMode" => api.set_dsd_mode(value),
            "audio.exclusive" => api.set_exclusive(on),
            "audio.reserve" => api.set_reserving(on),
            "audio.forceRate" => api.set_forcing_rate(on),
            "playback.gapless" => api.set_gapless(on),
            "playback.normalize" => api.set_normalize(on),
            "playback.keepQueue" => api.set_keep_queue(on),
            _ => return false,
        }
        true
    }

    /// Reads the queue page.
    pub(super) fn read_queue(&mut self) {
        let (rows, keys) = self.api.listen_rows(self.api.listen_selected(), "", true);
        let items: Vec<Item> = rows.into_iter().zip(keys).map(|(entry, key)| item(entry, key)).collect();
        let playing = self.api.listen_playing_key();
        self.show_queue(items, &playing);
    }

    pub(super) fn show_queue(&mut self, items: Vec<Item>, playing: &str) {
        let first = self.queue.is_none();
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
