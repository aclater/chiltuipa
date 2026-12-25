//! Everything that starts a song or puts one into the queue, and nothing else does: Enter, the menu,
//! playlists, results of sources, opened files, the queue page, the media keys.
//!
//! Why: a rule about what may play (a ban, a filter) holds only if there is no way around it. Chilpa's
//! player goes through its queue by itself (next, shuffle, repeat, the song it opens ahead), so what
//! is not in the queue cannot sound, and what is in it came through here.
//!
//! Invariants: no other file of this program calls a function of the facade that plays, queues or
//! resumes; `tests/one_way_in.rs` fails and names the file, the line and the call. The rows are given
//! with their paths, so that a rule can be asked about the song and not only about its file.

use super::{ban::PIECE, App};
use chilpa_api::open_media::OpenedMedia;
use chilpa_api::{FoundRow, Leads, TrackRow};

/// Where songs go that are added to the queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Behind everything.
    End,
    /// Right after what plays.
    Next,
    /// After what was put next.
    Later,
}

/// What became of songs that were asked for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Went {
    /// How many went to the queue.
    pub songs: usize,
    /// A sentence about songs that were left out; empty when none was. It is on the notice line
    /// already; a caller that says something of its own puts it behind that (`and`).
    pub left_out: String,
}

impl Went {
    fn all(songs: usize) -> Went {
        Went { songs, left_out: String::new() }
    }

    /// `said`, and what was left out behind it.
    pub fn and(&self, said: String) -> String {
        if self.left_out.is_empty() { said } else { format!("{said}. {}", self.left_out) }
    }
}

fn paths_of(rows: &[TrackRow]) -> Vec<String> {
    rows.iter().map(|row| row.path.clone()).collect()
}

impl App {
    /// The listener chose the song at `at`: it plays, with `rows` as the queue.
    pub fn start_song(&mut self, rows: &[TrackRow], at: usize) -> Went {
        if self.bans_any() {
            let (paths, at, went) = self.sift(rows, Some(at));
            if !paths.is_empty() {
                self.api.play_from(&paths, at);
            }
            return went;
        }
        self.api.play_from(&paths_of(rows), at);
        Went::all(rows.len())
    }

    /// The same for a list held as ids (the page of all tracks), whose rows are not read for it.
    pub fn start_id(&mut self, ids: &[i64], at: usize) -> Went {
        if self.bans_any() {
            let Some((paths, at, went)) = self.sift_ids(ids, at) else { return Went::default() };
            if !paths.is_empty() {
                self.api.play_from(&paths, at);
            }
            return went;
        }
        let Some(reader) = self.api.reader() else { return Went::default() };
        let (paths, start) = reader.paths_with_start(ids, at);
        let Some(start) = start else { return Went::default() };
        self.api.play_from(&paths, start);
        Went::all(paths.len())
    }

    /// Plays `rows` as a whole from the first (a mix, an album); no song of them was chosen.
    pub fn start_all(&mut self, rows: &[TrackRow]) -> Went {
        if self.bans_any() {
            let (paths, at, went) = self.sift(rows, None);
            if !paths.is_empty() {
                self.api.play_from(&paths, at);
            }
            return went;
        }
        self.api.play_from(&paths_of(rows), 0);
        Went::all(rows.len())
    }

    /// Plays a saved playlist, whose rows are `rows`. No song in the result: it has nothing to play.
    pub fn start_playlist(&mut self, id: i64, rows: &[TrackRow]) -> Went {
        // A plugin's playlist is a card and no saved list.
        if id < 0 {
            return self.start_all(rows);
        }
        if self.bans_any() {
            // Chilpa would read the list again itself and play all of it.
            let went = self.start_all(rows);
            if went.songs > 0 {
                self.api.playlist_started(id);
            }
            return went;
        }
        let (device, exact) = self.api.chosen_output();
        Went::all(self.api.play_saved_playlist(id, &device, exact).len())
    }

    /// Adds songs to the queue; they start if nothing plays.
    pub fn add_songs(&mut self, rows: &[TrackRow], place: Place) -> Went {
        let (paths, went) = if self.bans_any() {
            let (paths, _, went) = self.sift(rows, None);
            (paths, went)
        } else {
            (paths_of(rows), Went::all(rows.len()))
        };
        if paths.is_empty() {
            return went;
        }
        match place {
            Place::End => self.api.enqueue_here(&paths),
            Place::Next => self.api.play_next_here(&paths),
            Place::Later => {
                self.api.play_later_here(&paths, "");
            }
        }
        went
    }

    /// Plays the result of a source at `at` among the facade's hits.
    pub(super) fn start_hit(&mut self, at: usize) {
        let Some(hit) = self.api.found().get(at) else { return };
        let (artist, title) = (hit.artist.clone(), hit.title.clone());
        // Chilpa does not ask its list here, so it is asked also when the ban is not strict.
        if !self.may_play_hit(&artist, &title) {
            return;
        }
        let (device, exact) = self.api.chosen_output();
        self.api.play_hit(at, &device, exact);
        // The facade queues the other local results behind it.
        self.ban_looks();
    }

    /// Enter on what a source found: a song plays; a record or a playlist says where its page is.
    pub(super) fn start_found(&mut self, row: FoundRow) -> Leads {
        let opens = matches!(&row, FoundRow::Remote(r) if r.collection);
        if self.bans_any() && !opens {
            // The songs the row stands for, as rows (the facade takes a remote song into its catalogue first).
            let ids = self.api.found_track_ids(&row);
            let rows: Vec<TrackRow> = self.rows_of(&ids).into_iter().flatten().collect();
            if !self.sift(&rows, None).2.left_out.is_empty() {
                self.start_all(&rows);
                return Leads::Nowhere;
            }
        }
        let act = if opens { "open" } else { "play" };
        self.api.act_on_found(&[row], 0, act)
    }

    /// Makes a queue of files from outside; none of them plays until it is chosen on its page.
    pub(super) fn open_queue(&mut self, media: OpenedMedia) {
        self.api.open_media(media);
    }

    /// Does `act` on the row of a queue with that key: `play`, `move` to the row `target`, `remove`
    /// and what else the facade's menu of the row names.
    pub(super) fn queue_act(&mut self, key: &str, act: &str, target: &str) -> bool {
        if act == "play" && self.bans_any() && !self.may_play_row(key) {
            return false;
        }
        self.api.listen_row_action(key, act, target)
    }

    /// Puts a song that was taken out back at the end of the queue on the page.
    pub(super) fn queue_put_back(&mut self, row: &TrackRow) {
        if self.bans_any() && self.sift(std::slice::from_ref(row), Some(0)).2.songs == 0 {
            return;
        }
        let id = self.api.listen_selected();
        self.api.listen_add(id, std::slice::from_ref(&row.path));
    }

    /// The next or the previous queue on the queue page. Nothing plays.
    pub(super) fn queue_turn(&mut self, next: bool) {
        self.api.listen_command(if next { "next" } else { "previous" }, "", "");
    }

    /// Empties the queue (`clear`) or saves it as a playlist (`saveNamed`). Nothing plays.
    pub(super) fn queue_command(&mut self, act: &str, target: &str, name: &str) {
        if matches!(act, "clear" | "saveNamed") {
            self.api.listen_command(act, target, name);
        }
    }

    /// Plays the queue that waits, from where it stands.
    pub(super) fn start_queue(&mut self) {
        if self.bans_any() {
            let id = self.api.listen_selected();
            self.ban_clean(id, true, true);
            self.ban_looks();
        }
        self.api.listen_command("play", "", "");
    }

    /// Chilpa's infinite play: more songs like the last one come in when the queue runs out. Chilpa chooses
    /// them, keeps the switch in its settings and leaves out what its blacklist hides; the tick takes out
    /// what names a banned artist as a guest.
    pub(super) fn set_infinite(&mut self, on: bool) {
        self.api.set_infinite(on);
    }

    /// Pauses, or goes on with what was paused or left at the last end of the program.
    pub(super) fn hold_still(&mut self, paused: bool) {
        if !paused && self.bans_any() {
            let id = self.ban_queue();
            self.ban_clean(id, false, true);
        }
        self.api.set_paused(paused);
    }

    /// The next song.
    pub(super) fn go_next(&mut self) {
        // A banned song that sounded was left for the next one already.
        self.ban_sweep(PIECE);
        if self.bans_any() && self.ban_clean(self.ban_queue(), true, false) {
            return;
        }
        self.api.next_track();
    }

    /// The previous song, or the start of this one, as Chilpa's back button is set.
    pub(super) fn go_back(&mut self) {
        if self.bans_any() && self.ban_clean(self.ban_queue(), true, false) {
            return;
        }
        let (device, exact) = self.api.chosen_output();
        self.api.back_pressed(&device, exact);
    }

    // --- what `ban.rs` does to a queue, once it has looked at its rows ---

    /// Plays a row of a queue.
    pub(super) fn api_play_row(&mut self, key: &str) -> bool {
        self.api.listen_row_action(key, "play", "")
    }

    /// Takes the row at that place out of the queue that plays, if it is still to come.
    pub(super) fn api_drop_at(&mut self, index: usize) -> bool {
        self.api.remove_from_queue(index)
    }

    /// Takes a row out of a queue.
    pub(super) fn api_drop_row(&mut self, key: &str) {
        self.api.listen_row_action(key, "remove", "");
    }

    /// Takes a row that is still to come out of the playing queue, at once. False when it is no such row.
    pub(super) fn api_drop_ahead(&mut self, key: &str) -> bool {
        let mut parts = key.split(':');
        let (id, index) = (parts.next(), parts.nth(1).and_then(|index| index.parse().ok()));
        let playing = self.api.listen_playing_key();
        // Only the queue that plays is meant by a bare position, and only by the same reading of it.
        if playing.is_empty() || id != playing.split(':').next() || key.rsplit_once(':').map(|k| k.0) != playing.rsplit_once(':').map(|k| k.0) {
            return false;
        }
        index.is_some_and(|index| self.api.remove_from_queue(index))
    }
}
