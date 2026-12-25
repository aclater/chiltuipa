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

use super::App;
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
        self.api.play_from(&paths_of(rows), at);
        Went::all(rows.len())
    }

    /// The same for a list held as ids (the page of all tracks), whose rows are not read for it.
    pub fn start_id(&mut self, ids: &[i64], at: usize) -> Went {
        let Some(reader) = self.api.reader() else { return Went::default() };
        let (paths, start) = reader.paths_with_start(ids, at);
        let Some(start) = start else { return Went::default() };
        self.api.play_from(&paths, start);
        Went::all(paths.len())
    }

    /// Plays `rows` as a whole from the first (a mix, an album); no song of them was chosen.
    pub fn start_all(&mut self, rows: &[TrackRow]) -> Went {
        self.api.play_from(&paths_of(rows), 0);
        Went::all(rows.len())
    }

    /// Plays a saved playlist, whose rows are `rows`. No song in the result: it has nothing to play.
    pub fn start_playlist(&mut self, id: i64, rows: &[TrackRow]) -> Went {
        // A plugin's playlist is a card and no saved list. Chilpa plays a saved list in its own order only, so
        // a list shown in another order plays the rows as shown (Chilpa then does not count the play).
        if id < 0 || self.song_order(id).0 != chilpa_playlists::SongOrder::Own {
            return self.start_all(rows);
        }
        let (device, exact) = self.api.chosen_output();
        Went::all(self.api.play_saved_playlist(id, &device, exact).len())
    }

    /// Adds songs to the queue; they start if nothing plays.
    pub fn add_songs(&mut self, rows: &[TrackRow], place: Place) -> Went {
        let paths = paths_of(rows);
        match place {
            Place::End => self.api.enqueue_here(&paths),
            Place::Next => self.api.play_next_here(&paths),
            Place::Later => {
                self.api.play_later_here(&paths, "");
            }
        }
        Went::all(paths.len())
    }

    /// Plays these paths from the first, as a list of no smart playlist (a theme of `--play` made of playlists).
    pub(super) fn start_paths(api: &mut chilpa_api::Chilpa, paths: &[String]) {
        api.play_list(paths, false);
    }

    /// Adds these paths to the end of the queue (a refill of such a theme).
    pub(super) fn queue_paths(api: &mut chilpa_api::Chilpa, paths: &[String]) {
        api.enqueue_here(paths);
    }

    /// Plays the result of a source at `at` among the facade's hits.
    pub(super) fn start_hit(&mut self, at: usize) {
        let (device, exact) = self.api.chosen_output();
        self.api.play_hit(at, &device, exact);
    }

    /// Enter on what a source found: a song plays; a record or a playlist says where its page is.
    pub(super) fn start_found(&mut self, row: FoundRow) -> Leads {
        let act = if matches!(&row, FoundRow::Remote(r) if r.collection) { "open" } else { "play" };
        self.api.act_on_found(&[row], 0, act)
    }

    /// Makes a queue of files from outside; none of them plays until it is chosen on its page.
    pub(super) fn open_queue(&mut self, media: OpenedMedia) {
        self.api.open_media(media);
    }

    /// Does `act` on the row of a queue with that key: `play`, `move` to the row `target`, `remove`
    /// and what else the facade's menu of the row names.
    pub(super) fn queue_act(&mut self, key: &str, act: &str, target: &str) -> bool {
        self.api.listen_row_action(key, act, target)
    }

    /// Puts a song that was taken out back at the end of the queue on the page.
    pub(super) fn queue_put_back(&mut self, row: &TrackRow) {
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
        self.api.listen_command("play", "", "");
    }

    /// Chilpa's infinite play: more songs like the last one come in when the queue runs out. Chilpa chooses
    /// them, keeps the switch in its settings and leaves out what its blacklist hides.
    pub(super) fn set_infinite(&mut self, on: bool) {
        self.api.set_infinite(on);
    }

    /// Pauses, or goes on with what was paused or left at the last end of the program.
    pub(super) fn hold_still(&mut self, paused: bool) {
        self.api.set_paused(paused);
    }

    /// The next song.
    pub(super) fn go_next(&mut self) {
        self.api.next_track();
    }

    /// The previous song, or the start of this one, as Chilpa's back button is set.
    pub(super) fn go_back(&mut self) {
        let (device, exact) = self.api.chosen_output();
        self.api.back_pressed(&device, exact);
    }
}
