//! `chiltuipa --play WORDS` and `:play WORDS`: words to music that plays without end.
//!
//! The words are matched against the library (genre first, then artist, album, title, see
//! `chilpa_playlists::words`), saved as one of Chilpa's own smart playlists (the same words use the same
//! one) and played from a deck: every song once in a mixed order, then a new order, a refill from the
//! rules whenever the queue runs short. Chilpa's blacklist counts because its rules run through the
//! facade. Exactly one song, album or artist is a seed for Song Swarm; several meanings are asked
//! (one line, keys); nothing that fits starts nothing.
//!
//! Invariants: nothing is written but the one smart playlist of the words (marked in its description,
//! never an unmarked one of the same name); no setting of Chilpa is changed; the endless play ends when
//! another song than ours plays or playback stops; a refill never asks the library (the deck holds the
//! answer of the rules and is read again only when the library changed).

use super::App;
use chilpa_api::{Chilpa, Reader};
use chilpa_playlists::words::{find_genre, genre_words_rules, has_words, key, name_has_words, name_is, nearest_genres, rest, split, theme_rules, words_rules};
use chilpa_playlists::{plain, Deck};
use crossterm::event::{KeyCode, KeyEvent};
use serde_json::Value;
use std::collections::HashSet;

/// How the smart playlist of the words is marked, so that only ours is ever changed.
const MARK: &str = "Made by chiltuipa --play";
/// Fewer songs than this repeat soon.
const FEW: usize = 20;
/// Songs given to the player at the start; the queue length below which more are given, and how many at a
/// time: the player reads each file it is given, so a few a tick keep one tick short on a slow disk.
const BATCH: usize = 25;
const LOW: usize = 10;
const REFILL: usize = 1;
/// The most that are offered when several things are meant.
const OFFERED: usize = 4;
const NAME_SHOWN: usize = 48;
const NEAREST: usize = 3;

/// One song, one album or one artist that is the seed of a Song Swarm.
#[derive(Clone, Debug, PartialEq)]
pub enum Seed {
    Song(i64),
    Album(i64),
    Artist(String),
}

#[derive(Clone, Debug)]
pub struct Choice {
    pub label: String,
    pub seed: Seed,
}

/// What the words came to.
pub enum Outcome {
    Theme(Box<Theme>),
    Seed { seed: Seed, label: String },
    Ask(Vec<Choice>),
    /// Nothing fits: what to say; nothing starts.
    Nothing(String),
}

/// A theme that plays: the smart playlist, the deck and what was given to the queue.
pub struct Theme {
    /// Where the songs are read from: the smart playlist of the words and the playlists named by them.
    sources: Vec<Source>,
    /// The smart playlist of the words, which the queue is said to come from; none for playlists alone.
    origin: Option<i64>,
    /// Playlists are part of it: they are read again at each round, as nothing tells when one changed.
    lists: bool,
    line: String,
    deck: Deck,
    given: HashSet<String>,
    started: bool,
    stale: bool,
    /// The rules match more songs than were read.
    large: bool,
}

impl Theme {
    /// The one line that says what was understood and how much there is.
    pub fn line(&self) -> &str {
        &self.line
    }
}

/// What `:play` keeps between ticks.
#[derive(Default)]
pub struct PlayWords {
    theme: Option<Theme>,
    asking: Option<Vec<Choice>>,
}

fn time(api: &Chilpa, ms: u64) -> String {
    let minutes = (ms / 60_000) as i64;
    if minutes >= 60 {
        api.tf("{} h {} min", "{} h {} min", minutes, &[&(minutes / 60).to_string(), &(minutes % 60).to_string()])
    } else {
        api.tf("{} min", "{} min", minutes.max(1), &[&minutes.max(1).to_string()])
    }
}

fn matched(reader: &Reader, rules: &str) -> Result<usize, String> {
    let said: Value = serde_json::from_str(&reader.smart_list_preview(rules)).unwrap_or_default();
    match said["error"].as_str().filter(|e| !e.is_empty()) {
        Some(error) => Err(error.to_string()),
        None => Ok(said["matched"].as_u64().unwrap_or(0) as usize),
    }
}

/// The smart playlist of these words: made, or the one made before by the same words.
fn keep(api: &mut Chilpa, name: &str, rules: &str) -> Result<i64, String> {
    let lists: Vec<Value> = serde_json::from_str(&api.smart_lists_json()).unwrap_or_default();
    let mine = lists.iter().find(|l| l["name"] == name && l["description"] == MARK).and_then(|l| l["id"].as_i64());
    let said: Value = serde_json::from_str(&api.save_smart_list(mine.unwrap_or(0), name, MARK, rules)).unwrap_or_default();
    match said["id"].as_i64().filter(|id| *id > 0) {
        Some(id) => Ok(id),
        None => Err(said["error"].as_str().unwrap_or_default().to_string()),
    }
}

/// Where a theme's songs are read from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    /// A playlist of the library, of a server or of a plugin.
    Plain(i64),
    /// A smart playlist.
    Smart(i64),
}

/// The playlists the words name: those whose name is the words, and those whose name holds all of them.
#[derive(Default)]
struct Named {
    exact: Vec<(Source, String)>,
    holding: Vec<(Source, String)>,
}

/// Looks at the names of the playlists (Chilpa's own, imported ones, a server's) and of the smart playlists,
/// except the ones this program made for earlier words: those are no list of the listener's and must not
/// find themselves. Nothing is changed. An empty playlist is no theme.
fn named_playlists(api: &mut Chilpa, words: &[String]) -> Named {
    let mut all: Vec<(Source, String)> = api.cached_playlists().into_iter().filter(|p| p.track_count > 0).map(|p| (Source::Plain(p.id), p.name)).collect();
    let smart: Vec<Value> = serde_json::from_str(&api.smart_lists_json()).unwrap_or_default();
    all.extend(smart.iter().filter(|l| l["description"] != MARK).filter_map(|l| Some((Source::Smart(l["id"].as_i64()?), l["name"].as_str()?.to_string()))));
    let mut named = Named::default();
    for (source, name) in all {
        if name_is(&name, words) {
            named.exact.push((source, name));
        } else if name_has_words(&name, words) {
            named.holding.push((source, name));
        }
    }
    named
}

fn lists_label(api: &Chilpa, lists: &[(Source, String)]) -> String {
    match lists {
        [(_, name)] => api.tf("Playlist \"{}\"", "Playlist \"{}\"", 1, &[&plain(name, 40)]),
        _ => api.tf("{} playlist", "{} playlists", lists.len() as i64, &[&lists.len().to_string()]),
    }
}

/// The songs of the sources now that can play (each once, in the order of the sources), how long they are
/// together, and how many songs there are in all: Chilpa gives out at most 5,000 of a smart playlist, picked
/// at random (the order of our rules).
fn pool(api: &mut Chilpa, reader: &Reader, sources: &[Source]) -> (Vec<String>, u64, usize) {
    let (mut songs, mut ms, mut unread) = (Vec::new(), 0u64, 0usize);
    let mut seen: HashSet<String> = HashSet::new();
    for source in sources {
        let (rows, matched) = match source {
            Source::Smart(id) => {
                let (page, rows) = reader.smart_list_page(*id);
                let matched = serde_json::from_str::<Value>(&page).ok().and_then(|p| p["matched"].as_u64()).unwrap_or(0) as usize;
                (rows, matched)
            }
            Source::Plain(id) => {
                let rows = if *id < 0 { api.album_track_rows(*id) } else { api.playlist_rows(*id) };
                let all = rows.len();
                (rows, all)
            }
        };
        unread += matched.saturating_sub(rows.len());
        for row in rows.into_iter().filter(|row| row.available) {
            if seen.insert(row.path.clone()) {
                ms += row.duration_ms;
                songs.push(row.path);
            }
        }
    }
    let all = songs.len() + unread;
    (songs, ms, all)
}

fn seed_for(typed: &str) -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
    now ^ typed.len() as u64
}

/// A theme made of the rules (kept as one smart playlist) and of the playlists the words name: read and
/// ready to play, or why nothing fits. Songs both have are there once. Without rules that match, the
/// playlists alone are the theme.
fn theme_from(api: &mut Chilpa, reader: &Reader, typed: &str, label: &str, rules: Option<&str>, lists: &[(Source, String)], wider: bool) -> Outcome {
    let mut sources: Vec<Source> = lists.iter().map(|(source, _)| *source).collect();
    let mut origin = None;
    let mut shown = lists_label(api, lists);
    if let Some(rules) = rules {
        let count = match matched(reader, rules) {
            Ok(n) => n,
            Err(why) => return Outcome::Nothing(why),
        };
        if count == 0 && lists.is_empty() {
            return Outcome::Nothing(api.tf("Nothing fits {}: no song has all of it", "Nothing fits {}: no song has all of it", 1, &[&plain(label, 60)]));
        }
        if count > 0 {
            let words = split(typed).join(" ").to_lowercase();
            let name = if wider { format!("Play: {words} (wider)") } else { format!("Play: {words}") };
            let id = match keep(api, &plain(&name, 120), rules) {
                Ok(id) => id,
                Err(why) => return Outcome::Nothing(api.tf("The words could not be kept as a smart playlist: {}", "The words could not be kept as a smart playlist: {}", 1, &[&why])),
            };
            sources.insert(0, Source::Smart(id));
            origin = Some(id);
            let n = lists.len() as i64;
            shown = if lists.is_empty() { label.to_string() } else { api.tf("{} + {} playlist", "{} + {} playlists", n, &[label, &n.to_string()]) };
        }
    }
    let (songs, ms, all) = pool(api, reader, &sources);
    if songs.is_empty() {
        return Outcome::Nothing(api.tf("Nothing fits {}: no song can play", "Nothing fits {}: no song can play", 1, &[&plain(&shown, 60)]));
    }
    let songs_read = songs.len();
    let with_lists = !lists.is_empty();
    let (n, shown) = (all as i64, plain(&shown, NAME_SHOWN));
    // A playlist theme says its count, as the playlist does; the length of the whole is of no use to say.
    let line = if all > songs.len() {
        // More than Chilpa gives out at once: the length of the whole is not known, only of what was read.
        api.tf("{}: {} song, without end", "{}: {} songs, without end", n, &[&shown, &n.to_string()])
    } else if with_lists && songs.len() < FEW {
        api.tf("{}: {} song. They repeat soon", "{}: {} songs. They repeat soon", n, &[&shown, &n.to_string()])
    } else if with_lists {
        api.tf("{}: {} song", "{}: {} songs", n, &[&shown, &n.to_string()])
    } else if songs.len() < FEW && !wider {
        api.tf("{}: {} song, {}. They repeat soon", "{}: {} songs, {}. They repeat soon", n, &[&shown, &n.to_string(), &time(api, ms)])
    } else {
        api.tf("{}: {} song, {}, without end", "{}: {} songs, {}, without end", n, &[&shown, &n.to_string(), &time(api, ms)])
    };
    Outcome::Theme(Box::new(Theme {
        sources,
        origin,
        lists: !lists.is_empty(),
        line,
        deck: Deck::new(seed_for(typed), songs),
        given: HashSet::new(),
        started: false,
        stale: false,
        large: all > songs_read,
    }))
}

/// Both a genre and words were meant, each has songs and no song has both: the numbers, and the next step.
fn none_both(api: &Chilpa, reader: &Reader, genre: &str, names: &[String], left: &str) -> Option<String> {
    let (in_genre, with_words) = (matched(reader, &theme_rules(names, "", false)).ok()?, matched(reader, &theme_rules(&[], left, false)).ok()?);
    if in_genre == 0 || with_words == 0 {
        return None;
    }
    let (g, w) = (in_genre as i64, with_words as i64);
    Some(format!(
        "{} {} {} {}",
        api.tf("{}: {} song.", "{}: {} songs.", g, &[&plain(genre, 30), &g.to_string()]),
        api.tf("\"{}\": {} song.", "\"{}\": {} songs.", w, &[&plain(left, 30), &w.to_string()]),
        api.t("None is both."),
        api.tf("--wider plays \"{}\"", "--wider plays \"{}\"", 1, &[&plain(left, 30)]),
    ))
}

/// What the words mean. Reads the library; writes only the smart playlist of a theme.
///
/// The order of meanings, simply: a playlist whose name is the words wins and plays alone (the listener
/// named it, nothing is more exact). Otherwise a genre (with the rest of the words), a kind found in the
/// titles and albums, or the playlists whose names hold all the words make one theme together, each song
/// once. One artist, album or song is a Song Swarm, as before, and is asked about when it is not clear.
pub fn understand(api: &mut Chilpa, typed: &str, wider: bool) -> Outcome {
    let words = split(typed);
    if words.is_empty() {
        return Outcome::Nothing(api.t("Say what to play, for example :play hip hop christmas"));
    }
    let genres: Vec<String> = api.genres(usize::MAX).into_iter().map(|(name, _)| name).collect();
    let Some(reader) = api.reader() else { return Outcome::Nothing(api.t("The library cannot be read")) };
    let text = words.join(" ");
    let named = named_playlists(api, &words);
    if !named.exact.is_empty() {
        return theme_from(api, &reader, typed, "", None, &named.exact, wider);
    }
    let lists = named.holding;
    if let Some(hit) = find_genre(&words, &genres) {
        let left = rest(&words, Some(&hit));
        let label = if left.is_empty() { hit.names[0].clone() } else { format!("{} + \"{left}\"", hit.names[0]) };
        // --wider keeps the words alone: they are what the listener asked for, the genre only a class.
        let shown = if wider && !left.is_empty() { format!("\"{left}\"") } else { label };
        let outcome = theme_from(api, &reader, typed, &shown, Some(&theme_rules(&hit.names, &left, wider)), &lists, wider);
        if matches!(outcome, Outcome::Nothing(_)) && !wider && lists.is_empty() && !left.is_empty() {
            if let Some(said) = none_both(api, &reader, &hit.names[0], &hit.names, &left) {
                return Outcome::Nothing(said);
            }
        }
        return outcome;
    }
    let found = reader.find(&text, 8);
    if let Some(artist) = found.artists.iter().find(|a| key(&a.name) == key(&text)) {
        return Outcome::Seed { seed: Seed::Artist(artist.name.clone()), label: plain(&artist.name, 60) };
    }
    if matched(&reader, &genre_words_rules(&text)).is_ok_and(|n| n > 0) {
        return theme_from(api, &reader, typed, &format!("\"{text}\""), Some(&theme_rules(&[], &text, wider)), &lists, wider);
    }
    // Words that stand in the names of many albums or songs are a kind of music: all of them play.
    let titled = matched(&reader, &words_rules("title", &text)).unwrap_or(0);
    if found.albums.len() >= 2 || titled >= 2 {
        return theme_from(api, &reader, typed, &format!("\"{text}\""), Some(&theme_rules(&[], &text, wider)), &lists, wider);
    }
    if !lists.is_empty() {
        return theme_from(api, &reader, typed, "", None, &lists, wider);
    }
    let mut options: Vec<Choice> = Vec::new();
    for artist in found.artists.iter().take(2) {
        options.push(Choice { label: api.tf("artist {}", "artist {}", 1, &[&plain(&artist.name, 24)]), seed: Seed::Artist(artist.name.clone()) });
    }
    for album in found.albums.iter().take(1) {
        options.push(Choice { label: api.tf("album {}", "album {}", 1, &[&plain(&album.title, 24)]), seed: Seed::Album(album.id) });
    }
    if let Some(song) = found.tracks.iter().find(|t| titled == 1 && has_words(&t.title, &words)) {
        options.push(Choice { label: api.tf("song {}", "song {}", 1, &[&plain(&song.title, 24)]), seed: Seed::Song(song.id) });
    }
    options.truncate(OFFERED);
    match options.len() {
        0 => {
            let near = nearest_genres(&text, &genres, NEAREST);
            let said = api.tf("Nothing fits \"{}\"", "Nothing fits \"{}\"", 1, &[&plain(&text, 40)]);
            Outcome::Nothing(if near.is_empty() { said } else { format!("{said}. {} {}", api.t("Nearest genres:"), near.iter().map(|g| plain(g, 30)).collect::<Vec<_>>().join(", ")) })
        }
        1 => Outcome::Seed { label: plain(&text, 60), seed: options.remove(0).seed },
        _ => Outcome::Ask(options),
    }
}

impl PlayWords {
    /// A question about the words waits for a key.
    pub(super) fn asking_words(&self) -> bool {
        self.asking.is_some()
    }
}

impl App {
    /// Whether a question about the words waits for a key; it comes first and alone on the last line.
    pub fn question_waits(&self) -> bool {
        self.rating_waits() || self.play.asking.is_some()
    }

    /// `:play WORDS [--wider]`.
    pub(super) fn play_command(&mut self, rest: &str) -> Result<(), String> {
        let (typed, wider) = match rest.trim_end().strip_suffix("--wider") {
            Some(words) => (words.trim(), true),
            None => (rest.trim(), false),
        };
        match understand(&mut self.api, typed, wider) {
            Outcome::Nothing(why) => Err(why),
            outcome => {
                self.play_begin(outcome);
                Ok(())
            }
        }
    }

    /// Starts what the words came to. A player that plays takes the new list over.
    pub fn play_begin(&mut self, outcome: Outcome) {
        self.play.asking = None;
        match outcome {
            Outcome::Nothing(why) => self.notice = why,
            Outcome::Ask(options) => {
                let list: Vec<String> = options.iter().enumerate().map(|(i, c)| format!("{} {}", i + 1, c.label)).collect();
                self.notice = format!("{} {} · Esc {}", self.api.t("Which one?"), list.join(" · "), self.api.t("cancels"));
                self.play.asking = Some(options);
            }
            Outcome::Seed { seed, label } => {
                let found = match &seed {
                    Seed::Song(id) => Some(*id),
                    Seed::Album(id) => self.editions_of(*id).into_iter().flat_map(|(_, _, rows)| rows).map(|row| row.id).find(|id| *id > 0),
                    Seed::Artist(name) => {
                        let albums: Vec<i64> = self.api.artist_albums(name).iter().map(|a| a.id).collect();
                        albums.into_iter().flat_map(|id| self.editions_of(id)).flat_map(|(_, _, rows)| rows).map(|row| row.id).find(|id| *id > 0)
                    }
                };
                match found {
                    Some(id) => {
                        self.play.theme = None;
                        self.mix_from_id(id);
                        self.notice = self.api.tf("Song Swarm from {}", "Song Swarm from {}", 1, &[&label]);
                    }
                    None => self.notice = self.api.tf("Nothing can start from {}", "Nothing can start from {}", 1, &[&label]),
                }
            }
            Outcome::Theme(mut theme) => {
                let first = theme.deck.take(BATCH);
                match theme.origin {
                    Some(id) => self.api.use_smart_list(id, "play", &first),
                    None => Self::start_paths(&mut self.api, &first),
                }
                theme.given.extend(first);
                self.notice = theme.line.clone();
                self.play.theme = Some(*theme);
            }
        }
    }

    /// The key that answers the question: a number chooses, anything else leaves it.
    pub(super) fn play_answer(&mut self, event: KeyEvent) {
        let Some(options) = self.play.asking.take() else { return };
        let chosen = match event.code {
            KeyCode::Char(c) => c.to_digit(10).and_then(|n| n.checked_sub(1)).and_then(|n| options.get(n as usize)).cloned(),
            _ => None,
        };
        let Some(choice) = chosen else {
            self.notice = self.api.t("Nothing was started");
            return;
        };
        let outcome = Outcome::Seed { seed: choice.seed, label: choice.label };
        self.play_begin(outcome);
    }

    /// The library changed: the rules are asked again when the reading is through.
    pub(super) fn play_library_changed(&mut self) {
        if let Some(theme) = &mut self.play.theme {
            theme.stale = true;
        }
    }

    /// Keeps the queue filled from the deck, and ends the endless play when the listener went elsewhere.
    pub fn play_tick(&mut self) -> bool {
        let Some(theme) = &mut self.play.theme else { return false };
        if !theme.started {
            theme.started = theme.given.contains(&self.now.path);
            return false;
        }
        // Another song, or nothing left to play: the endless play is over.
        if if self.now.path.is_empty() { self.now.count == 0 } else { !theme.given.contains(&self.now.path) } {
            self.play.theme = None;
            return false;
        }
        // A theme larger than Chilpa gives out at once is read again, at random, when a round is over; so is one with
        // playlists in it (nothing tells when one changed), so that songs added to them join at the next round.
        theme.stale |= theme.deck.round_over() && (theme.large || theme.lists);
        if theme.stale && !self.api.scan_status().running {
            theme.stale = false;
            if let Some(reader) = self.api.reader() {
                let (songs, _, _) = pool(&mut self.api, &reader, &theme.sources);
                if !songs.is_empty() {
                    theme.deck.refresh(songs);
                }
            }
        }
        if self.now.count.saturating_sub(self.now.index + 1) < LOW {
            let more = theme.deck.take(REFILL);
            match theme.origin {
                Some(id) => self.api.use_smart_list(id, "queue", &more),
                None => Self::queue_paths(&mut self.api, &more),
            }
            theme.given.extend(more);
        }
        false
    }
}
