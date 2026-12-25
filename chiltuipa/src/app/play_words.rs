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
use chilpa_playlists::words::{find_genre, genre_words_rules, has_words, key, nearest_genres, rest, split, theme_rules, words_rules};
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
const NAME_SHOWN: usize = 22;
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
    id: i64,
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

/// The songs the rules choose now that can play, how long they are together, and how many songs the rules
/// match in all: Chilpa gives out at most 5,000 of them, picked at random (the order of these rules).
fn pool(reader: &Reader, id: i64) -> (Vec<String>, u64, usize) {
    let (page, rows) = reader.smart_list_page(id);
    let matched = serde_json::from_str::<Value>(&page).ok().and_then(|p| p["matched"].as_u64()).unwrap_or(0) as usize;
    let rows: Vec<_> = rows.into_iter().filter(|row| row.available).collect();
    (rows.iter().map(|r| r.path.clone()).collect(), rows.iter().map(|r| r.duration_ms).sum(), matched.max(rows.len()))
}

fn seed_for(typed: &str) -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
    now ^ typed.len() as u64
}

/// A theme made of these rules: saved, read and ready to play, or why nothing fits.
fn theme_from(api: &mut Chilpa, reader: &Reader, typed: &str, label: &str, rules: &str, wider: bool) -> Outcome {
    let count = match matched(reader, rules) {
        Ok(n) => n,
        Err(why) => return Outcome::Nothing(why),
    };
    if count == 0 {
        return Outcome::Nothing(api.tf("Nothing fits {}: no song has all of it", "Nothing fits {}: no song has all of it", 1, &[&plain(label, 60)]));
    }
    let words = split(typed).join(" ").to_lowercase();
    let name = if wider { format!("Play: {words} (wider)") } else { format!("Play: {words}") };
    let id = match keep(api, &plain(&name, 120), rules) {
        Ok(id) => id,
        Err(why) => return Outcome::Nothing(api.tf("The words could not be kept as a smart playlist: {}", "The words could not be kept as a smart playlist: {}", 1, &[&why])),
    };
    let (songs, ms, all) = pool(reader, id);
    if songs.is_empty() {
        return Outcome::Nothing(api.tf("Nothing fits {}: no song can play", "Nothing fits {}: no song can play", 1, &[&plain(label, 60)]));
    }
    let songs_read = songs.len();
    let (n, shown) = (all as i64, plain(label, NAME_SHOWN));
    let line = if all > songs.len() {
        // More than Chilpa gives out at once: the length of the whole is not known, only of what was read.
        api.tf("{}: {} song, without end", "{}: {} songs, without end", n, &[&shown, &n.to_string()])
    } else if songs.len() < FEW && !wider {
        api.tf("{}: {} song, {}. Few: they repeat soon; --wider lets others in", "{}: {} songs, {}. Few: they repeat soon; --wider lets others in", n, &[&shown, &n.to_string(), &time(api, ms)])
    } else {
        api.tf("{}: {} song, {}, without end", "{}: {} songs, {}, without end", n, &[&shown, &n.to_string(), &time(api, ms)])
    };
    Outcome::Theme(Box::new(Theme { id, line, deck: Deck::new(seed_for(typed), songs), given: HashSet::new(), started: false, stale: false, large: all > songs_read }))
}

/// What the words mean. Reads the library; writes only the smart playlist of a theme.
pub fn understand(api: &mut Chilpa, typed: &str, wider: bool) -> Outcome {
    let words = split(typed);
    if words.is_empty() {
        return Outcome::Nothing(api.t("Say what to play, for example :play hip hop christmas"));
    }
    let genres: Vec<String> = api.genres(usize::MAX).into_iter().map(|(name, _)| name).collect();
    let Some(reader) = api.reader() else { return Outcome::Nothing(api.t("The library cannot be read")) };
    let text = words.join(" ");
    if let Some(hit) = find_genre(&words, &genres) {
        let left = rest(&words, Some(&hit));
        let label = if left.is_empty() { hit.names[0].clone() } else { format!("{} + \"{left}\"", hit.names[0]) };
        return theme_from(api, &reader, typed, &label, &theme_rules(&hit.names, &left, wider), wider);
    }
    let found = reader.find(&text, 8);
    if let Some(artist) = found.artists.iter().find(|a| key(&a.name) == key(&text)) {
        return Outcome::Seed { seed: Seed::Artist(artist.name.clone()), label: plain(&artist.name, 60) };
    }
    if matched(&reader, &genre_words_rules(&text)).is_ok_and(|n| n > 0) {
        return theme_from(api, &reader, typed, &format!("\"{text}\""), &theme_rules(&[], &text, wider), wider);
    }
    // Words that stand in the names of many albums or songs are a kind of music: all of them play.
    let titled = matched(&reader, &words_rules("title", &text)).unwrap_or(0);
    if found.albums.len() >= 2 || titled >= 2 {
        return theme_from(api, &reader, typed, &format!("\"{text}\""), &theme_rules(&[], &text, wider), wider);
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
                self.api.use_smart_list(theme.id, "play", &first);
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
        // A theme larger than Chilpa gives out at once is read again, at random, when a round is over.
        theme.stale |= theme.deck.round_over() && theme.large;
        if theme.stale && !self.api.scan_status().running {
            theme.stale = false;
            if let Some(reader) = self.api.reader() {
                let (songs, _, _) = pool(&reader, theme.id);
                if !songs.is_empty() {
                    theme.deck.refresh(songs);
                }
            }
        }
        if self.now.count.saturating_sub(self.now.index + 1) < LOW {
            let more = theme.deck.take(REFILL);
            self.api.use_smart_list(theme.id, "queue", &more);
            theme.given.extend(more);
        }
        false
    }
}
