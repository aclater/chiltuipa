//! The engine of the player host on Chilpa's facade: it plays, and tells the host what the queue
//! and the sound look like now.
//!
//! # What the queue is
//!
//! Only the active queue buffer of the facade is the queue. Its rows come from `listen_rows`, and
//! each has a key `buffer:epoch:index` that stays with the entry when the queue is moved, shuffled
//! or has things taken out. A key is given a number from a counter (never reused), so the host
//! pairs the same entry with itself, also when the same song stands twice. A library track is its
//! library id; anything else (a loose file, a server song) is given a number from
//! [`INTERNED_FROM`] up by path, with its text kept here.
//!
//! # What it costs
//!
//! The rows are read again only when `listen_json`'s revision changed, or the library changed
//! (`library_changed`, read in [`Engine::tick`]); an ordinary observation is that one call, the
//! playing numbers and a copy of the list. The reading of the revision is the only part that grows
//! with the queue: the facade hashes the queue to make it.
//!
//! # What the facade refuses
//!
//! Moving or removing the entry that plays is refused by the facade; the answer is
//! `EngineError::Failed`, nothing is pretended. `Enqueue ... After` has no facade call and is
//! `Unsupported`. With nothing playing, `Next` and `Later` put the tracks in the queue without
//! starting it (the facade's own `play_next` and `enqueue` would replace the queue and start).

use std::collections::HashMap;
use std::time::{Duration, Instant};

use chilpa_api::{Chilpa, Repeat as FacadeRepeat, TrackEntry};
use chilpa_remote::observe::{Observed, ObservedItem, ObservedText};
use chilpa_remote::state::{Mode, Repeat, INTERNED_FROM};
use chilpa_remote::RepeatMode;
use chilpa_tui_player::{Engine, EngineError, EnqueueAt, PlayerCmd, QueueCmd};

/// The facade is run (`poll`) at most this often, however often the loop turns.
const POLL_EVERY: Duration = Duration::from_millis(100);
/// How long the revision of the facade's queue is trusted without looking, when nothing cheap moved.
const REVISION_EVERY: Duration = Duration::from_secs(2);
/// Longest path kept for an entry (bytes), as the host allows.
const MAX_PATH: usize = 4096;

/// One row of the queue as last read.
struct Row {
    /// The facade's key.
    key: String,
    /// The entry's place in the facade's own list, as the last field of the key.
    index: usize,
}

/// A path the engine gave a number to, and what it says about it.
struct Interned {
    path: String,
    text: ObservedText,
}

/// The player's engine: Chilpa's facade behind the host's trait.
pub struct FacadeEngine {
    api: Chilpa,
    rows: Vec<Row>,
    /// The id of the active queue buffer; 0 when there is none.
    active: u64,
    items: Vec<ObservedItem>,
    /// Row key to the number the host sees; only keys that are in the queue are kept.
    keys: HashMap<String, u64>,
    next_key: u64,
    /// The revision of `listen_json` the rows were read at, and when it was last looked at.
    seen: Option<String>,
    checked: Option<Instant>,
    /// What the cheap calls said then: place in the list, its length, shuffle.
    signature: (usize, usize, bool),
    dirty: bool,
    reads: u64,
    library_rev: u64,
    interned: HashMap<u64, Interned>,
    by_path: HashMap<String, u64>,
    next_interned: u64,
    /// Text of the entry the cursor is on, by its index in the facade's list.
    cursor_text: Option<(usize, ObservedText)>,
    volume: (u64, u8),
    last_poll: Option<Instant>,
}

impl FacadeEngine {
    /// Takes a facade that has had `start_services` and an output chosen.
    pub fn new(api: Chilpa) -> FacadeEngine {
        FacadeEngine {
            api,
            rows: Vec::new(),
            active: 0,
            items: Vec::new(),
            keys: HashMap::new(),
            next_key: 1,
            seen: None,
            checked: None,
            signature: (usize::MAX, 0, false),
            dirty: true,
            reads: 0,
            library_rev: 1,
            interned: HashMap::new(),
            by_path: HashMap::new(),
            next_interned: INTERNED_FROM,
            cursor_text: None,
            volume: (u64::MAX, 100),
            last_poll: None,
        }
    }

    /// The facade, for what the engine does not cover (and for tests).
    pub fn api(&mut self) -> &mut Chilpa {
        &mut self.api
    }

    /// How many times the whole list of rows was read. It must not go up while nothing changes.
    pub fn row_reads(&self) -> u64 {
        self.reads
    }

    /// Reads the rows again if the facade's revision, or the library, says they changed. The revision
    /// is made by hashing the whole queue (25 ms at 10,000 entries in a debug build), so it is looked
    /// at only when something cheap moved (the place, the length, shuffle), after a command of ours,
    /// when the library changed, and at least every [`REVISION_EVERY`] otherwise.
    fn refresh(&mut self) {
        let now = self.api.now_playing();
        let signature = (now.index, now.queue_len, self.api.shuffle());
        let due = self.checked.is_none_or(|t| t.elapsed() >= REVISION_EVERY);
        if !(self.dirty || due || signature != self.signature) {
            return;
        }
        self.checked = Some(Instant::now());
        self.signature = signature;
        let json: serde_json::Value = serde_json::from_str(&self.api.listen_json()).unwrap_or_default();
        let revision = json["revision"].as_str().map(str::to_owned);
        if !self.dirty && revision.is_some() && revision == self.seen {
            return;
        }
        let active = json["active"].as_str().and_then(|a| a.parse::<u64>().ok()).unwrap_or(0);
        self.active = active;
        self.read_rows(active);
        self.seen = revision;
        self.dirty = false;
    }

    fn read_rows(&mut self, active: u64) {
        self.reads += 1;
        let (entries, keys) = if active == 0 { Default::default() } else { self.api.listen_rows(active, "", true) };
        let cursor = self.api.now_playing().index;
        let mut old = std::mem::take(&mut self.keys);
        self.rows.clear();
        self.items.clear();
        self.cursor_text = None;
        for (entry, key) in entries.into_iter().zip(keys) {
            let TrackEntry::Track(t) = entry else { continue };
            let Some(index) = key.rsplit(':').next().and_then(|i| i.parse::<usize>().ok()) else { continue };
            let text = ObservedText { title: t.title.clone(), artist: t.artist.clone(), album: t.album.clone(), duration_ms: t.duration_ms };
            let track = match u64::try_from(t.id) {
                Ok(id) if id > 0 => id,
                _ => self.intern_with(&t.path, Some(text.clone())),
            };
            let number = old.remove(&key).unwrap_or_else(|| {
                self.next_key += 1;
                self.next_key - 1
            });
            self.keys.insert(key.clone(), number);
            if index == cursor {
                self.cursor_text = Some((index, text));
            }
            self.items.push(ObservedItem { track, key: Some(number) });
            self.rows.push(Row { key, index });
        }
    }

    fn intern_with(&mut self, path: &str, text: Option<ObservedText>) -> u64 {
        let number = *self.by_path.entry(path.to_owned()).or_insert_with(|| {
            self.next_interned += 1;
            self.next_interned - 1
        });
        let name = path.rsplit('/').next().unwrap_or(path).to_owned();
        let entry = self.interned.entry(number).or_insert_with(|| Interned {
            path: path.to_owned(),
            text: ObservedText { title: name, artist: String::new(), album: String::new(), duration_ms: 0 },
        });
        if let Some(text) = text {
            entry.text = text;
        }
        number
    }

    /// The files behind these track numbers, in order. `None` if one cannot be found.
    fn paths_of(&mut self, tracks: &[u64]) -> Option<Vec<String>> {
        let ids: Vec<i64> = tracks.iter().filter(|t| **t < INTERNED_FROM).filter_map(|t| i64::try_from(*t).ok()).collect();
        let mut library = if ids.is_empty() {
            Vec::new()
        } else {
            let found = self.api.reader()?.paths(&ids);
            if found.len() != ids.len() {
                return None;
            }
            found
        }
        .into_iter();
        tracks.iter().map(|t| if *t < INTERNED_FROM { library.next() } else { self.interned.get(t).map(|i| i.path.clone()) }).collect()
    }

    fn enqueue(&mut self, tracks: &[u64], at: EnqueueAt) -> Result<(), EngineError> {
        let paths = self.paths_of(tracks).ok_or(EngineError::Failed)?;
        let (playing, active) = (self.api.now_playing().playing, self.active);
        match (at, playing || active == 0) {
            (EnqueueAt::After(_), _) => return Err(EngineError::Unsupported),
            (EnqueueAt::Next, true) => self.api.play_next_here(&paths),
            (EnqueueAt::Later, true) => self.api.enqueue_here(&paths),
            (_, false) => {
                self.refresh();
                let (before, target) = (self.rows.len(), self.rows.iter().position(|r| r.index == self.api.now_playing().index).and_then(|c| self.rows.get(c + 1)).map(|r| r.key.clone()));
                self.api.listen_add(active, &paths);
                if let (EnqueueAt::Next, Some(target)) = (at, target) {
                    self.dirty = true;
                    self.refresh();
                    let added: Vec<String> = self.rows[before.min(self.rows.len())..].iter().map(|r| r.key.clone()).collect();
                    for key in added {
                        self.api.listen_row_action(&key, "move", &target);
                    }
                }
            }
        }
        Ok(())
    }

    fn run_queue(&mut self, cmd: QueueCmd) -> Result<(), EngineError> {
        match cmd {
            QueueCmd::Enqueue { tracks, at } => self.enqueue(&tracks, at),
            QueueCmd::PlayTracks { tracks, start } => {
                let paths = self.paths_of(&tracks).ok_or(EngineError::Failed)?;
                self.api.play_from(&paths, start);
                Ok(())
            }
            QueueCmd::PlayIndex(i) => {
                let key = self.rows.get(i).ok_or(EngineError::Failed)?.key.clone();
                if self.api.listen_row_action(&key, "play", "") { Ok(()) } else { Err(EngineError::Failed) }
            }
            QueueCmd::Remove(at) => {
                // All that can go go; the entry that plays is refused by the facade and that is `Failed`.
                let keys: Vec<String> = at.iter().filter_map(|i| self.rows.get(*i).map(|r| r.key.clone())).collect();
                let all = keys.len() == at.len();
                let refused = keys.iter().map(|key| self.api.listen_row_action(key, "remove", "")).filter(|done| !done).count();
                if all && refused == 0 { Ok(()) } else { Err(EngineError::Failed) }
            }
            QueueCmd::Move { from, after } => self.move_row(from, after),
            QueueCmd::Clear => {
                self.api.clear_queue();
                Ok(())
            }
        }
    }

    /// Moves a row to just after another (`None`: to the front). The facade's `move` puts the entry
    /// where the target stands: after it when it moves forward, before it when it moves back. So
    /// "after A" is A itself going forward, and the entry that follows A going back.
    fn move_row(&mut self, from: usize, after: Option<usize>) -> Result<(), EngineError> {
        let key = self.rows.get(from).ok_or(EngineError::Failed)?.key.clone();
        let target = match after {
            Some(a) if a >= self.rows.len() => return Err(EngineError::Failed),
            Some(a) if from < a => self.rows[a].key.clone(),
            Some(a) => match self.rows.get(a + 1) {
                Some(next) if a + 1 != from => next.key.clone(),
                _ => return Ok(()),
            },
            None if from == 0 => return Ok(()),
            None => self.rows[0].key.clone(),
        };
        if self.api.listen_row_action(&key, "move", &target) { Ok(()) } else { Err(EngineError::Failed) }
    }
}

impl Engine for FacadeEngine {
    fn observe(&mut self) -> Observed {
        self.refresh();
        let now = self.api.now_playing();
        let (playing, paused, seconds, total) = (now.playing, now.paused, now.seconds, now.total_seconds);
        let (index, title, artist, album) = (now.index, now.title.clone(), now.artist.clone(), now.album.clone());
        let current = self.rows.iter().position(|r| r.index == index);
        let revision = self.api.volume_revision();
        if self.volume.0 != revision {
            self.volume = (revision, self.api.player_volume().percent);
        }
        let repeat = match self.api.repeat() {
            FacadeRepeat::Off => Repeat::Off,
            FacadeRepeat::All => Repeat::All,
            FacadeRepeat::One => Repeat::One,
        };
        let live = (playing && !title.is_empty()).then(|| ObservedText { title, artist, album, duration_ms: (total.max(0.0) * 1000.0) as u64 });
        Observed {
            queue: self.items.clone(),
            current,
            mode: match (playing, paused) {
                (true, false) => Mode::Playing,
                (true, true) => Mode::Paused,
                _ => Mode::Stopped,
            },
            position_ms: (seconds.max(0.0) * 1000.0) as u64,
            rate_milli: 1000,
            volume: self.volume.1,
            shuffle: self.api.shuffle(),
            repeat,
            now_playing: current.and_then(|_| live.or_else(|| self.cursor_text.as_ref().map(|(_, t)| t.clone()))),
            texts: HashMap::new(),
        }
    }

    fn player(&mut self, cmd: PlayerCmd) -> Result<(), EngineError> {
        let now = self.api.now_playing();
        let (playing, paused, seconds, total) = (now.playing, now.paused, now.seconds, now.total_seconds);
        match cmd {
            // As the window does it (app/actions.rs): resume what is paused, else play the chosen queue.
            PlayerCmd::Play if paused => self.api.set_paused(false),
            PlayerCmd::Play if !playing => self.api.listen_command("play", "", ""),
            PlayerCmd::Play => {}
            PlayerCmd::Pause if playing && !paused => self.api.set_paused(true),
            PlayerCmd::Pause => {}
            PlayerCmd::Toggle => self.api.set_paused(playing && !paused),
            PlayerCmd::Stop => self.api.stop(),
            PlayerCmd::Next => self.api.next_track(),
            PlayerCmd::Previous => {
                let (device, exact) = self.api.chosen_output();
                self.api.previous_track(&device, exact);
            }
            PlayerCmd::Seek { to_ms } => self.api.seek(to_ms as f64 / 1000.0),
            PlayerCmd::SeekBy { by_ms } => {
                let to = (seconds + by_ms as f64 / 1000.0).max(0.0);
                self.api.seek(if total > 0.0 { to.min(total) } else { to });
            }
            PlayerCmd::SetVolume(v) => {
                if self.api.player_volume().locked {
                    return Err(EngineError::Failed);
                }
                self.api.set_player_volume(v);
            }
            PlayerCmd::Shuffle(on) => self.api.set_shuffle(on),
            PlayerCmd::Repeat(mode) => self.api.set_repeat(match mode {
                RepeatMode::All => FacadeRepeat::All,
                RepeatMode::One => FacadeRepeat::One,
                _ => FacadeRepeat::Off,
            }),
        }
        Ok(())
    }

    fn queue(&mut self, cmd: QueueCmd) -> Result<(), EngineError> {
        self.refresh();
        let result = self.run_queue(cmd);
        // Whatever it did, the rows are read again at the next look.
        self.dirty = true;
        result
    }

    fn save(&mut self) -> Result<(), EngineError> {
        // The facade writes the queue as it is edited; this writes it down once more, with the
        // place in it. Only if the user keeps the queue: a save never changes that setting, and
        // `set_keep_queue(false)` would delete the files.
        if self.api.keep_queue() {
            self.api.set_keep_queue(true);
        }
        Ok(())
    }

    fn library_rev(&mut self) -> u64 {
        self.library_rev
    }

    fn intern(&mut self, path: &str) -> Option<u64> {
        if path.is_empty() || path.len() > MAX_PATH || path.contains('\0') {
            return None;
        }
        Some(self.intern_with(path, None))
    }

    fn text(&mut self, track: u64) -> Option<ObservedText> {
        self.interned.get(&track).map(|i| i.text.clone())
    }

    fn tick(&mut self) {
        let now = Instant::now();
        if self.last_poll.is_some_and(|t| now.duration_since(t) < POLL_EVERY) {
            return;
        }
        self.last_poll = Some(now);
        self.api.poll();
        if self.api.library_changed() {
            self.library_rev += 1;
            self.dirty = true;
        }
    }
}
