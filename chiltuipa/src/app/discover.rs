//! Discover on the home page: records of the own library that are like what was played lately.
//!
//! The score and the reasons are `chilpa-mix` (`discover`); this file reads the library into it, keeps the
//! answer for the day, and words the reasons through the catalogs.
//!
//! Invariants: the library is read only through `chilpa-api`; what takes long (the ids of the records and the
//! genres of each) runs on the query thread, the records themselves are read 500 at a time on the tick, never
//! more than `CANDIDATES` of them, so 100,000 songs cost the same as 3,000 records; the list is a pure
//! function of the records, the taste, the day and the ban rule, so it is the same for the whole day, in
//! memory and (the ids and the reason as data) in the program's own cache folder, never in Chilpa's data;
//! another day, or `:discover again`, makes a new one; nothing is computed while the setting is off; banned
//! records hidden by album or genre are left out by the library's own listing (asked for a kept list too), and
//! artists are dropped by the `Allow` the window was given, when the list is made and again when it is
//! read back from the cache.

use super::{App, Item};
use chilpa_api::{Album, Filter, TrackOrder};
use chilpa_mix::{discover, Allow, DiscoverReason as Reason, Everything, Record};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

/// What Chilpa's own blacklist hides, as the rule `chilpa-mix` asks for.
struct Hidden(HashSet<String>);

impl Allow for Hidden {
    fn may_be_chosen(&self, _: i64, artists: &[&str]) -> bool {
        !artists.iter().any(|name| self.0.contains(*name))
    }
}

/// Every rule at once: all of them must allow.
struct Both(Vec<Arc<dyn Allow + Send + Sync>>);

impl Allow for Both {
    fn may_be_chosen(&self, id: i64, artists: &[&str]) -> bool {
        self.0.iter().all(|rule| rule.may_be_chosen(id, artists))
    }
}

/// Rows of the shelf.
pub const LIMIT: usize = 20;
/// Records of the recently played section that make the taste.
const TASTE: usize = 10;
/// How many of the records played last are kept out of Discover.
const LATELY: usize = 100;
/// Records read for the score, at most.
const CANDIDATES: usize = 3_000;
/// Records read in one tick.
const CHUNK: usize = 250;
const MOST_GENRES: usize = 200;
const GENRE_CHARS: usize = 256;
const HEADER: &str = "chiltuipa discover 1";

/// One row of the shelf: the record and why it is there, as data.
#[derive(Clone, Debug)]
pub struct Found {
    pub album: Album,
    pub reason: Reason,
}

/// What the thread read: the taste, and the candidates with their genres.
struct Read {
    taste: Vec<i64>,
    /// Each genre name once; the candidates point into it.
    names: Vec<String>,
    candidates: Vec<(i64, Vec<u16>)>,
}

enum Phase {
    Idle,
    Reading { day: i64, job: Receiver<Option<Read>> },
    Fetching { day: i64, read: Read, at: usize, records: Vec<(Record, Album)> },
}

pub struct Discover {
    /// The day of `found`; `None` before the first list.
    day: Option<i64>,
    found: Vec<Found>,
    phase: Phase,
    /// When a list could not be made (the library could not be read); no new try for a minute.
    failed: Option<std::time::Instant>,
    /// Who may be chosen; the one rule every list of ours is given.
    allow: Arc<dyn Allow + Send + Sync>,
    /// Which records of the list Chilpa's library shows now. A list from the cache file is on the page only
    /// after this was asked, and it is asked again whenever the page is read again.
    visible: HashSet<i64>,
    /// That question on its way.
    check: Option<Receiver<HashSet<i64>>>,
    /// Since when the page has been waiting for a list, and whether that is long enough for the place to say so.
    waiting_since: Option<std::time::Instant>,
    late: bool,
}

impl Default for Discover {
    fn default() -> Discover {
        Discover { day: None, found: Vec::new(), phase: Phase::Idle, failed: None, allow: Arc::new(Everything), visible: HashSet::new(), check: None, waiting_since: None, late: false }
    }
}

impl Discover {
    pub fn busy(&self) -> bool {
        self.check.is_some() || !matches!(self.phase, Phase::Idle)
    }
}

/// How long the place waits for a list before it says there is nothing yet (a new profile whose library is still
/// being read, a library that cannot be read).
pub(super) const WAITS_FOR_LIST: std::time::Duration = std::time::Duration::from_secs(5);

/// Days since the epoch, by the system clock.
fn today() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| (d.as_secs() / 86_400) as i64)
}

/// The program's own cache file of the list of the day.
fn cache_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))?;
    Some(base.join("chiltuipa/discover"))
}

/// The biggest cache file read (a list of 20 is well under 8 KiB; a bigger file is not ours).
const CACHE_BYTES: u64 = 64 * 1024;

/// Text for one field: control characters and the invisible ones that reorder or hide text (direction
/// marks, zero-width, byte order mark) become a space, and no more than `GENRE_CHARS` characters stay.
fn plain(text: &str) -> String {
    text.chars().take(GENRE_CHARS).map(|c| if c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}') { ' ' } else { c }).collect()
}

/// The text of the cache file; nothing when there is none or when it is bigger than it can be.
fn cache_text() -> Option<String> {
    use std::io::Read as _;
    let mut text = String::new();
    std::fs::File::open(cache_path()?).ok()?.take(CACHE_BYTES + 1).read_to_string(&mut text).ok()?;
    (text.len() as u64 <= CACHE_BYTES).then_some(text)
}

/// Writes the cache file by a temporary file of its own that must not exist yet (owner only), then a rename.
fn cache_write(day: i64, picks: &[(i64, Reason)]) -> bool {
    use std::io::Write as _;
    let Some(path) = cache_path() else { return false };
    let part = path.with_extension(format!("part{}", std::process::id()));
    let _ = std::fs::remove_file(&part);
    let made = path.parent().is_some_and(|folder| std::fs::create_dir_all(folder).is_ok());
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let done = made && options.open(&part).and_then(|mut f| f.write_all(write(day, picks).as_bytes())).and_then(|()| std::fs::rename(&part, &path)).is_ok();
    if !done {
        let _ = std::fs::remove_file(&part);
    }
    done
}

/// The list as text: the header, the day, then one line for each record: id, kind, what the kind needs.
pub fn write(day: i64, picks: &[(i64, Reason)]) -> String {
    let mut out = format!("{HEADER}\n{day}\n");
    for (id, reason) in picks {
        let (kind, arg) = match reason {
            Reason::LikeRecord { title } => ("like", plain(title)),
            Reason::SameGenre { genre } => ("genre", plain(genre)),
            Reason::SameDecade { decade } => ("decade", decade.to_string()),
            Reason::SameArtistNew { artist } => ("artist", plain(artist)),
            Reason::NotPlayedYet => ("new", String::new()),
        };
        out.push_str(&format!("{id}\t{kind}\t{arg}\n"));
    }
    out
}

/// The list of a text written by [`write()`]; `None` when it is not one.
pub fn read(text: &str) -> Option<(i64, Vec<(i64, Reason)>)> {
    let mut lines = text.lines();
    if lines.next()? != HEADER {
        return None;
    }
    let day = lines.next()?.parse().ok()?;
    let mut picks = Vec::new();
    for line in lines.take(LIMIT + 1) {
        let mut part = line.splitn(3, '\t');
        let id: i64 = part.next()?.parse().ok()?;
        let (kind, arg) = (part.next()?, plain(part.next()?));
        let reason = match kind {
            "like" => Reason::LikeRecord { title: arg },
            "genre" => Reason::SameGenre { genre: arg },
            "decade" => Reason::SameDecade { decade: arg.parse().ok()? },
            "artist" => Reason::SameArtistNew { artist: arg },
            "new" => Reason::NotPlayedYet,
            _ => return None,
        };
        picks.push((id, reason));
    }
    (picks.len() <= LIMIT).then_some((day, picks))
}

/// The reason in the listener's words. Literals, so that the extractor sees every text.
pub fn say(reason: &Reason) -> String {
    match reason {
        Reason::LikeRecord { title } => chilpa_i18n::t_args("Like {}", &[title]),
        Reason::SameGenre { genre } => chilpa_i18n::t_args("Same genre: {}", &[genre]),
        Reason::SameDecade { decade } => chilpa_i18n::t_args("Same decade: the {}s", &[&decade.to_string()]),
        Reason::SameArtistNew { artist } => chilpa_i18n::t_args("More by {}", &[artist]),
        Reason::NotPlayedYet => chilpa_i18n::t("Not played yet"),
    }
}

/// The ids of the records, the genres of each and, when there are too many, those that share a genre with the
/// taste first. Read on the query thread.
fn gather(reader: &chilpa_api::Reader, taste: Vec<i64>) -> Read {
    let all = Filter::default();
    let ids = reader.snapshot(&all, TrackOrder::Title).album_ids;
    let facets = reader.facets(&all);
    let mut genres: HashMap<i64, Vec<u16>> = HashMap::new();
    let mut names: Vec<String> = Vec::new();
    for (n, genre) in facets.genres.iter().filter(|g| !g.key.trim().is_empty()).take(MOST_GENRES).enumerate() {
        names.push(plain(&genre.key));
        for id in reader.snapshot(&Filter { genres: vec![genre.key.clone()], ..Filter::default() }, TrackOrder::Title).album_ids {
            genres.entry(id).or_default().push(n as u16);
        }
    }
    let liked: HashSet<&u16> = taste.iter().filter_map(|id| genres.get(id)).flatten().collect();
    let mut first: Vec<i64> = taste.clone();
    let mut rest: Vec<i64> = Vec::new();
    let known: HashSet<i64> = taste.iter().copied().collect();
    for id in ids {
        if known.contains(&id) {
            continue;
        }
        if genres.get(&id).is_some_and(|g| g.iter().any(|g| liked.contains(g))) {
            first.push(id);
        } else {
            rest.push(id);
        }
    }
    first.extend(rest);
    first.truncate(CANDIDATES.max(taste.len()));
    let candidates = first.into_iter().map(|id| (id, genres.remove(&id).unwrap_or_default())).collect();
    Read { taste, names, candidates }
}

impl App {
    /// Puts another rule of who may be chosen into every list of Discover (the Ban Hammer, when it is here).
    pub fn set_discover_allow(&mut self, allow: Arc<dyn Allow + Send + Sync>) {
        self.discover.allow = allow;
        self.discover.day = None;
        self.discover.found.clear();
        self.discover_want(false);
        self.home.dirty = true;
    }

    /// The one place that says who may be in Discover: what Chilpa's blacklist hides (when it is switched on) and
    /// the rule the window was given with `set_discover_allow` (Ban Hammer). Asked when a list is made and
    /// again when one is read back from the cache, so a name put on the list since never appears.
    fn discover_rule(&mut self, names: &[&str]) -> Arc<dyn Allow + Send + Sync> {
        let on = serde_json::from_str::<serde_json::Value>(&self.api.blacklist_summary_json()).ok()
            .and_then(|v| v.get("enabled").and_then(serde_json::Value::as_bool)).unwrap_or(true);
        let mut hidden = HashSet::new();
        if on {
            for name in names.iter().copied().collect::<HashSet<_>>() {
                if self.api.blacklist_artist_blocked(name) {
                    hidden.insert(name.to_string());
                }
            }
        }
        Arc::new(Both(vec![Arc::new(Hidden(hidden)), Arc::clone(&self.discover.allow)]))
    }

    /// Asks for the list of the day when the setting is on: from memory, then from the cache file, else a new one.
    pub(super) fn discover_want(&mut self, again: bool) {
        if !self.config.home_discover || !matches!(self.discover.phase, Phase::Idle) || self.discover.failed.is_some_and(|at| at.elapsed().as_secs() < 60) {
            return;
        }
        let day = today();
        if !again && self.discover.day == Some(day) {
            self.discover_check();
            return;
        }
        if !again && self.discover_load(day) {
            self.discover_check();
            return;
        }
        if self.worker.is_none() {
            self.worker = self.api.query_worker();
        }
        let taste: Vec<i64> = self.played_albums(TASTE);
        let (tell, job) = channel();
        let sent = self.worker.as_ref().is_some_and(|worker| {
            worker.submit_checked(move |reader| {
                let _ = tell.send(reader.ok().map(|reader| gather(reader, taste)));
            })
        });
        if sent {
            self.discover.phase = Phase::Reading { day, job };
        } else {
            self.worker = None;
        }
    }

    /// Asks the library which records of the list it still shows. Its listing leaves out what the blacklist hides
    /// by artist, album or genre, which a record asked for by its id does not; so the rule is Chilpa's own.
    fn discover_check(&mut self) {
        if self.worker.is_none() {
            self.worker = self.api.query_worker();
        }
        let wanted: HashSet<i64> = self.discover.found.iter().map(|f| f.album.id).collect();
        let (tell, answer) = channel();
        let sent = self.worker.as_ref().is_some_and(|worker| {
            worker.submit_checked(move |reader| {
                if let Ok(reader) = reader {
                    let _ = tell.send(reader.snapshot(&Filter::default(), TrackOrder::Title).album_ids.into_iter().filter(|id| wanted.contains(id)).collect());
                }
            })
        });
        if sent {
            self.discover.check = Some(answer);
        } else {
            self.worker = None;
        }
    }

    /// The ids of the records played last, newest first (Chilpa's own order "last played", records never played left out).
    fn played_albums(&mut self, limit: usize) -> Vec<i64> {
        self.api.albums_sorted(chilpa_api::AlbumSort::LastPlayed, limit, 0).into_iter().filter(|a| a.play_count > 0).map(|a| a.id).collect()
    }

    /// The records played lately, as many as the Recently played shelf can show and more.
    fn played_lately(&mut self) -> std::collections::HashSet<i64> {
        self.played_albums(LATELY).into_iter().collect()
    }

    /// The list of today from the cache file; false when there is none.
    fn discover_load(&mut self, day: i64) -> bool {
        let Some((saved, picks)) = cache_text().and_then(|text| read(&text)) else { return false };
        if saved != day {
            return false;
        }
        let ids: Vec<i64> = picks.iter().map(|(id, _)| *id).collect();
        let mut albums: HashMap<i64, Album> = self.api.albums_by_ids(&ids).into_iter().map(|a| (a.id, a)).collect();
        let lately = self.played_lately();
        albums.retain(|id, _| !lately.contains(id));
        let artists: Vec<String> = albums.values().map(|a| a.artist.clone()).collect();
        let allow = self.discover_rule(&artists.iter().map(String::as_str).collect::<Vec<_>>());
        let found = picks.into_iter().filter_map(|(id, reason)| albums.remove(&id).map(|album| Found { album, reason }))
            .filter(|f| allow.may_be_chosen(f.album.id, &[f.album.artist.as_str()])).collect();
        self.discover.day = Some(day);
        self.discover.found = found;
        self.home.dirty = true;
        true
    }

    /// Takes the library's answers and moves a list that is being made one step on; true when the page has something new.
    pub(super) fn discover_tick(&mut self) -> bool {
        let mut new = false;
        if let Some(answer) = self.discover.check.take() {
            match answer.try_recv() {
                Ok(visible) if visible != self.discover.visible => {
                    self.discover.visible = visible;
                    self.home.dirty = true;
                    new = true;
                }
                Err(TryRecvError::Empty) => self.discover.check = Some(answer),
                // Nothing new, or a library that could not be read: the next visit asks again.
                Ok(_) | Err(TryRecvError::Disconnected) => {}
            }
        }
        let stepped = self.discover_step();
        // The place of the shelf does not stand there for ever: after a few seconds without a list it says so, in
        // the same row (nothing moves), and it is taken away when the work ends with nothing to show.
        if !self.discover.busy() {
            self.discover.waiting_since = None;
            self.discover.late = false;
        } else {
            let since = *self.discover.waiting_since.get_or_insert_with(std::time::Instant::now);
            if !self.discover.late && since.elapsed() >= WAITS_FOR_LIST {
                self.discover.late = true;
                self.home.dirty = true;
                new = true;
            }
        }
        stepped || new
    }

    /// Moves a list that is being made one step on.
    fn discover_step(&mut self) -> bool {
        match std::mem::replace(&mut self.discover.phase, Phase::Idle) {
            Phase::Idle => false,
            Phase::Reading { day, job } => match job.try_recv() {
                Ok(Some(read)) => {
                    self.discover.phase = Phase::Fetching { day, read, at: 0, records: Vec::new() };
                    false
                }
                Err(TryRecvError::Empty) => {
                    self.discover.phase = Phase::Reading { day, job };
                    false
                }
                // A library that could not be read: no list today; the next visit asks again.
                Ok(None) | Err(TryRecvError::Disconnected) => {
                    self.discover.failed = Some(std::time::Instant::now());
                    false
                }
            },
            Phase::Fetching { day, read, at, mut records } => {
                let end = (at + CHUNK).min(read.candidates.len());
                let wanted: Vec<i64> = read.candidates[at..end].iter().map(|(id, _)| *id).collect();
                let mut albums: HashMap<i64, Album> = self.api.albums_by_ids(&wanted).into_iter().map(|a| (a.id, a)).collect();
                for (id, genres) in &read.candidates[at..end] {
                    if let Some(album) = albums.remove(id) {
                        let record = Record {
                            id: album.id,
                            title: album.title.clone(),
                            artist: album.artist.clone(),
                            genres: genres.iter().filter_map(|n| read.names.get(usize::from(*n)).cloned()).collect(),
                            year: album.year,
                            plays: u32::try_from(album.play_count).unwrap_or(u32::MAX),
                            last_played_day: None,
                        };
                        records.push((record, album));
                    }
                }
                if end < read.candidates.len() {
                    self.discover.phase = Phase::Fetching { day, read, at: end, records };
                    return false;
                }
                self.discover_finish(day, &read.taste, records);
                true
            }
        }
    }

    fn discover_finish(&mut self, day: i64, taste: &[i64], records: Vec<(Record, Album)>) {
        // Switched off while the list was being made: nothing is shown and nothing is kept.
        if !self.config.home_discover {
            return;
        }
        // A record played lately is never chosen (the last 100 played): left out here, except the taste's own, which
        // shape the list and are left out of it by `discover` itself.
        let lately = self.played_lately();
        let records: Vec<(Record, Album)> = records.into_iter().filter(|(record, _)| !lately.contains(&record.id) || taste.contains(&record.id)).collect();
        let plain_records: Vec<Record> = records.iter().map(|(record, _)| record.clone()).collect();
        let artists: Vec<&str> = plain_records.iter().map(|r| r.artist.as_str()).collect();
        let allow = self.discover_rule(&artists);
        let picks = discover(&plain_records, taste, day, LIMIT, allow.as_ref());
        let mut albums: HashMap<i64, Album> = records.into_iter().map(|(record, album)| (record.id, album)).collect();
        let saved: Vec<(i64, Reason)> = picks.iter().map(|p| (p.id, p.reason.clone())).collect();
        self.discover.found = picks.into_iter().filter_map(|p| albums.remove(&p.id).map(|album| Found { album, reason: p.reason })).collect();
        // Made from the library's own listing just now, so nothing in it is hidden; a check asked for the list before is void.
        self.discover.visible = saved.iter().map(|(id, _)| *id).collect();
        self.discover.check = None;
        // A list made from nothing (an empty library that is still being read) is not
        // kept for the day: the next visit makes it again, so the first day is not spent on an empty shelf.
        // A list made while nothing was played (no taste) is shown but not kept either: with the first play the
        // next visit makes it again with the reasons of the real taste, and that list is kept.
        if saved.is_empty() || taste.is_empty() {
            self.home.dirty = true;
            return;
        }
        self.discover.day = Some(day);
        cache_write(day, &saved);
        self.home.dirty = true;
    }

    /// For tests: a list that is being read and never answers, started `seconds` ago (`0` ends it).
    #[doc(hidden)]
    pub fn discover_stall(&mut self, seconds: u64) {
        if seconds == 0 {
            self.discover.phase = Phase::Idle;
            self.discover.waiting_since = None;
        } else {
            let (_keep, job) = std::sync::mpsc::channel();
            std::mem::forget(_keep);
            self.discover.phase = Phase::Reading { day: 0, job };
            self.discover.waiting_since = std::time::Instant::now().checked_sub(std::time::Duration::from_secs(seconds));
        }
        self.discover.late = false;
        self.discover.found.clear();
        self.home.dirty = true;
    }

    /// The rows of the shelf under its heading; none when there is no list.
    pub(super) fn discover_items(&mut self) -> Vec<Item> {
        if !self.config.home_discover {
            return Vec::new();
        }
        // The place is kept from the first frame, at its final height, while the list is made or checked: when it
        // arrives nothing moves, and the cursor, a key or a click stays on what the listener saw. Lines (the screen
        // reader mode) have no place to keep, and nothing is put into what is being read.
        if self.discover.busy() && !self.reader.on {
            return vec![Item::Heading(self.api.t("Discover")), Item::Waiting(if self.discover.late { self.api.t("Nothing for Discover yet; it comes by itself") } else { self.api.t("Putting the list together") })];
        }
        if self.discover.found.is_empty() {
            return Vec::new();
        }
        // A record played lately is never here, whatever list it was in when it was played.
        let lately = self.played_lately();
        let rows: Vec<Item> = self.discover.found.iter().filter(|f| self.discover.visible.contains(&f.album.id) && !lately.contains(&f.album.id)).map(|f| Item::Found { album: f.album.clone(), why: say(&f.reason) }).collect();
        if rows.is_empty() {
            return Vec::new();
        }
        std::iter::once(Item::Heading(self.api.t("Discover"))).chain(rows).collect()
    }

    /// `:discover on | off | again`.
    pub(super) fn discover_command(&mut self, rest: &str) -> Result<(), String> {
        match rest {
            "on" | "off" => {
                self.config.home_discover = rest == "on";
                if rest == "on" {
                    self.discover_want(false);
                }
                self.home.dirty = true;
                self.config.save()
            }
            "again" => {
                if !self.config.home_discover {
                    return Err(self.api.t("Discover is off; type :discover on first"));
                }
                if self.discover.busy() {
                    self.notice = self.api.t("Making another list for Discover");
                    return Ok(());
                }
                self.discover.found.clear();
                self.discover.day = None;
                self.discover.failed = None;
                self.discover_want(true);
                self.notice = self.api.t("Making another list for Discover");
                Ok(())
            }
            _ => Err(self.api.t("Use :discover on, :discover off or :discover again")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_is_written_and_read_back_whatever_the_reason() {
        let picks = vec![
            (3, Reason::LikeRecord { title: "Fugue Album 9".into() }),
            (4, Reason::SameGenre { genre: "Garage".into() }),
            (5, Reason::SameDecade { decade: 1990 }),
            (6, Reason::SameArtistNew { artist: "A\tB\nC".into() }),
            (7, Reason::NotPlayedYet),
        ];
        let (day, back) = read(&write(20_000, &picks)).unwrap();
        assert_eq!(day, 20_000);
        assert_eq!(back.len(), 5);
        assert_eq!(back[0], picks[0]);
        assert_eq!(back[3].1, Reason::SameArtistNew { artist: "A B C".into() }, "a tab or a line break cannot split a line");
        assert_eq!(back[4], picks[4]);
    }

    #[test]
    fn a_broken_or_foreign_file_is_no_list() {
        for text in ["", "other\n1\n", "chiltuipa discover 1\nx\n", "chiltuipa discover 1\n5\n1\tnonsense\tx\n", "chiltuipa discover 1\n5\nx\tnew\t\n"] {
            assert!(read(text).is_none(), "{text:?}");
        }
        assert_eq!(read("chiltuipa discover 1\n5\n").map(|l| l.1.len()), Some(0));
    }

    #[test]
    fn the_reasons_are_said_in_words() {
        assert_eq!(say(&Reason::LikeRecord { title: "Fugue Album 9".into() }), "Like Fugue Album 9");
        assert_eq!(say(&Reason::SameGenre { genre: "Garage".into() }), "Same genre: Garage");
        assert_eq!(say(&Reason::SameDecade { decade: 1990 }), "Same decade: the 1990s");
        assert_eq!(say(&Reason::SameArtistNew { artist: "Kinks".into() }), "More by Kinks");
        assert_eq!(say(&Reason::NotPlayedYet), "Not played yet");
    }
}
