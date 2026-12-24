//! The state of the window in the terminal, and what each action does.
//!
//! The facade says which action a key or a command line is. What an action
//! does to the window is each frontend's own; the desktop's is in
//! `WindowActions.qml`, and this follows it, steps and all.

use crate::art::Gallery;
use crate::config::Config;
use crate::editions::{self, Song};

/// The part of a record that is its whole disc in one file.
const WHOLE_DISC: usize = 1000;
use crate::keys;
use crate::term::Terminal;
use chilpa_api::navigation::{Route, Screen, Tabs};
use chilpa_api::format::clock;
use chilpa_api::{Album, Artist, Chilpa, Filter, Marks, Pressed, QueryWorker, Repeat, Scope, TrackEntry, TrackRow, VolumeView};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

/// The keymap a console starts with until the listener chooses one.
const KEYMAP: &str = "ui.keys.keymap";
/// Rows read from the library at a time.
const PAGE: usize = 128;
/// The command words that are this window's own.
const OWN_COMMANDS: &[&str] = &["add ", "keyline off", "keyline on", "q", "qa", "quit", "tabclose"];

/// What a page of the window lists. Long lists hold ids and read their rows
/// as they are shown.
#[derive(Default)]
pub enum Rows {
    #[default]
    Loading,
    Albums(Vec<i64>),
    Artists(Vec<Artist>),
    Tracks(Vec<i64>),
    /// A record, a search or a queue: rows with headings, and a key each
    /// where the facade gave one.
    Mixed(Vec<Item>),
    Failed(String),
}

// Made a screenful at a time and dropped with the frame.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug)]
pub enum Item {
    Heading(String),
    Album(Album),
    Artist(Artist),
    Track { row: TrackRow, key: String },
    /// A result of a source, by its place among the results.
    Hit { at: usize, title: String, detail: String, playable: bool },
    /// A result of a source that speaks the native protocol, as the window of
    /// Chilpa takes it: by its found row, and acted on through that.
    Source { row: chilpa_api::FoundRow, title: String, detail: String, playable: bool },
    /// One edition of a record, when it has several: opens that edition alone.
    Edition { album_id: i64, part: usize, label: String, detail: String },
}

impl Rows {
    pub fn len(&self) -> usize {
        match self {
            Rows::Loading | Rows::Failed(_) => 0,
            Rows::Albums(ids) | Rows::Tracks(ids) => ids.len(),
            Rows::Artists(artists) => artists.len(),
            Rows::Mixed(items) => items.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[derive(Default)]
pub struct Page {
    pub rows: Rows,
    pub cursor: usize,
    /// The first row on screen.
    pub top: usize,
    albums: HashMap<usize, Vec<Album>>,
    tracks: HashMap<usize, Vec<Option<TrackRow>>>,
}

/// The line at the bottom while a command is typed.
#[derive(Default)]
pub struct CommandLine {
    pub text: String,
    pub at: usize,
    pub error: String,
    pub choices: Vec<String>,
    pub choice: Option<usize>,
    history: Vec<String>,
    history_at: usize,
    draft: String,
}

pub struct Menu {
    pub entries: Vec<(String, String)>,
    pub cursor: usize,
    path: String,
    album_id: i64,
    artist: String,
}

/// A text over the page: the keys, or the help of the command line.
pub struct Sheet {
    pub title: String,
    pub lines: Vec<(String, String)>,
    pub top: usize,
}

/// The transport as it is drawn, copied from the facade on each tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Playing {
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub artwork: String,
    pub playing: bool,
    pub paused: bool,
    pub live: bool,
    pub seconds: f64,
    pub total: f64,
    /// The file's format, and what the device was opened with.
    pub source: String,
    pub output: String,
    pub bit_perfect: bool,
    pub index: usize,
    pub count: usize,
    pub error: String,
}

/// What the output did to the samples, in the facade's words.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Verdict {
    pub status: String,
    pub summary: String,
    pub processing: String,
}

type Loaded = (u64, Rows);

pub struct App {
    pub api: Chilpa,
    pub terminal: Terminal,
    pub gallery: Gallery,
    pub tabs: Tabs,
    pub pages: HashMap<u64, Page>,
    pub queue: Option<Page>,
    pub lyrics: bool,
    /// The cover and nothing else: the immersive view.
    pub immersive: bool,
    pub command: Option<CommandLine>,
    pub sheet: Option<Sheet>,
    pub menu: Option<Menu>,
    pub now: Playing,
    pub verdict: Verdict,
    pub device: (String, String),
    pub volume: VolumeView,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub lyric_lines: Vec<String>,
    pub lyric_at: i32,
    pub scan: String,
    pub notice: String,
    /// The question to a track's server that a play or add waits for.
    pub reach: crate::reach::Reach,
    pub filter_text: String,
    pub quit: bool,
    pub config: Config,
    ctrl_c: Option<Instant>,
    pending_z: bool,
    /// The terminal tells every key apart (the kitty keyboard protocol).
    pub every_key: bool,
    /// Rows the list had room for when it was last drawn.
    pub room: usize,
    /// Where pictures were drawn in the last frame, and which.
    pub drawn: Vec<(String, ratatui::layout::Rect)>,
    filter: Filter,
    worker: Option<QueryWorker>,
    /// For each record shown as one entry: how many rows of the library it stands for.
    joined: HashMap<i64, usize>,
    /// The entries that stand for a compilation a server tore apart (one album for each artist).
    various: std::collections::HashSet<i64>,
    /// How many folders of the record on the page were left out (the cap).
    more_folders: usize,
    /// Every album of the library, as the page of a record finds its other folders in them.
    every_album: Option<Vec<Album>>,
    /// The compilations a server tore apart, as the ids of their parts; read with `every_album`.
    torn: Option<Vec<Vec<i64>>>,
    tell: Sender<Loaded>,
    told: Receiver<Loaded>,
    /// The listener's marks as last read; none after a change.
    marks: Option<Marks>,
    art_revision: i32,
    lyrics_seen: u64,
    volume_seen: u64,
    outputs_seen: u64,
    scan_seen: u64,
    /// The folder `:add` is reading, until the scan ends and the bar says so.
    reading: Option<std::path::PathBuf>,
}

fn route(screen: Screen, id: i64, key: &str) -> Route {
    Route { screen, id, key: key.to_string() }
}

impl App {
    pub fn new(mut api: Chilpa, terminal: Terminal, every_key: bool) -> App {
        // Vi unless the listener chose a keymap. Choosing one through the
        // facade also writes it down, and the desktop reads the same
        // setting; it is put back to "never chosen".
        if api.preference(KEYMAP).is_none_or(|chosen| chosen.is_empty()) {
            api.keys_command("keymap", "vi");
            api.remember_preference(KEYMAP, "");
        }
        let mut tabs = Tabs::at(Route::of(Screen::Albums));
        tabs.open(Route::of(Screen::Artists));
        tabs.open(Route::of(Screen::Tracks));
        tabs.activate(0);
        let (tell, told) = channel();
        let gallery = Gallery::new(terminal.art.clone());
        let mut app = App {
            shuffle: api.shuffle(),
            repeat: api.repeat(),
            art_revision: api.artwork_rev(),
            api,
            terminal,
            gallery,
            tabs,
            pages: HashMap::new(),
            queue: None,
            lyrics: false,
            immersive: false,
            command: None,
            sheet: None,
            menu: None,
            now: Playing::default(),
            verdict: Verdict::default(),
            device: Default::default(),
            volume: VolumeView::default(),
            lyric_lines: Vec::new(),
            lyric_at: -1,
            scan: String::new(),
            notice: String::new(),
            reach: Default::default(),
            filter_text: String::new(),
            quit: false,
            config: Config::load(),
            ctrl_c: None,
            pending_z: false,
            every_key,
            room: 20,
            drawn: Vec::new(),
            filter: Filter::default(),
            worker: None,
            joined: HashMap::new(),
            various: std::collections::HashSet::new(),
            more_folders: 0,
            every_album: None,
            torn: None,
            tell,
            told,
            marks: None,
            lyrics_seen: 0,
            volume_seen: u64::MAX,
            outputs_seen: u64::MAX,
            scan_seen: u64::MAX,
            reading: None,
        };
        app.load();
        app.tick();
        app
    }

    // --- pages -----------------------------------------------------------

    /// The list the cursor is in: the queue while it is open, or the page.
    pub fn page(&mut self) -> &mut Page {
        if let Some(queue) = &mut self.queue {
            return queue;
        }
        self.pages.entry(self.tabs.visit()).or_default()
    }

    /// Reads the page the active tab is on, unless it is there already.
    fn load(&mut self) {
        let visit = self.tabs.visit();
        if self.pages.contains_key(&visit) {
            return;
        }
        self.pages.insert(visit, Page::default());
        self.read_page(visit, self.tabs.current());
    }

    fn read_page(&mut self, visit: u64, at: Route) {
        let filter = self.filter.clone();
        match at.screen {
            Screen::Albums | Screen::Library => {
                let order = self.api.album_order();
                // A filter is a query over tracks; its records are what is
                // left of the grid.
                self.ask(visit, move |reader| {
                    if filter.query.is_some() {
                        Rows::Albums(reader.snapshot(&filter, chilpa_api::TrackOrder::Album).album_ids)
                    } else {
                        Rows::Albums(reader.albums_view(&order, "", "", &filter).ids)
                    }
                });
            }
            Screen::Artists => self.ask(visit, |reader| Rows::Artists(reader.artists("album"))),
            Screen::Tracks => self.ask(visit, move |reader| Rows::Tracks(reader.snapshot(&filter, chilpa_api::TrackOrder::Title).ids)),
            Screen::Artist => {
                let albums = self.api.artist_albums(&at.key);
                self.fill(visit, Rows::Albums(albums.iter().map(|a| a.id).collect()));
            }
            Screen::Album => {
                let items = self.album_items(at.id, &at.key);
                self.fill(visit, Rows::Mixed(items));
            }
            Screen::Search => {
                let (target, text) = at.key.split_once(' ').unwrap_or(("all", &at.key));
                let (target, text) = (target.to_string(), text.to_string());
                // Asks the plugins too; what they find arrives with a tick.
                self.api.search_in(&text, 200, &target);
                if target == "all" || target == "local" {
                    self.ask(visit, move |reader| {
                        let found = reader.find(&text, 100);
                        let mut items = Vec::new();
                        let mut part = |name: &str, rows: Vec<Item>| {
                            if !rows.is_empty() {
                                items.push(Item::Heading(name.to_string()));
                                items.extend(rows);
                            }
                        };
                        part("Artists", found.artists.into_iter().map(Item::Artist).collect());
                        part("Albums", crate::copies::collapse(found.albums).into_iter().map(Item::Album).collect());
                        // By record, in the record's order, so that a song which is on
                        // several records says which one each is.
                        if !found.tracks.is_empty() {
                            items.push(Item::Heading("Tracks".to_string()));
                            let mut records: Vec<(i64, Vec<chilpa_api::TrackRow>)> = Vec::new();
                            for row in found.tracks {
                                match records.iter_mut().find(|(id, _)| *id == row.album_id && row.album_id != 0) {
                                    Some((_, rows)) => rows.push(row),
                                    None => records.push((row.album_id, vec![row])),
                                }
                            }
                            for (_, mut rows) in records {
                                rows.sort_by_key(|row| (row.disc, row.number));
                                let first = &rows[0];
                                let by = [first.album.clone(), first.artist.clone(), first.quality.brief(), editions::folder(&first.path)];
                                items.push(Item::Heading(format!("  {}", by.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "))));
                                items.extend(rows.into_iter().map(|row| Item::Track { row, key: String::new() }));
                            }
                        }
                        Rows::Mixed(items)
                    });
                } else {
                    self.fill(visit, Rows::Mixed(Vec::new()));
                }
            }
            other => self.fill(visit, Rows::Failed(format!("The {} page is not in the console version", other.name()))),
        }
    }

    /// Reads on the facade's query thread; the rows come back with a tick.
    fn ask(&mut self, visit: u64, read: impl FnOnce(&chilpa_api::Reader) -> Rows + Send + 'static) {
        if self.worker.is_none() {
            self.worker = self.api.query_worker();
        }
        let tell = self.tell.clone();
        let sent = self.worker.as_ref().is_some_and(|worker| {
            worker.submit_checked(move |reader| {
                let _ = tell.send((visit, match reader {
                    Ok(reader) => read(reader),
                    Err(why) => Rows::Failed(why.to_string()),
                }));
            })
        });
        if !sent {
            self.worker = None;
            let why = self.api.now_playing().error.clone();
            self.fill(visit, Rows::Failed(why));
        }
    }

    fn fill(&mut self, visit: u64, rows: Rows) {
        // One entry for each record, however many folders hold it.
        let rows = match rows {
            Rows::Albums(ids) if ids.len() > 1 => {
                // In chunks, as the library asks for a few hundred at a time.
                let albums = crate::copies::read_in_chunks(&ids, |chunk| self.api.albums_by_ids(chunk));
                // A compilation the server made one album for each artist of is one entry.
                let groups = crate::copies::compilation_parts(&albums, |id| self.api.album_track_rows(id));
                let (listed, various) = crate::copies::join_compilations(&ids, &groups);
                let (kept, counts) = crate::copies::join_ids(&listed, &albums);
                // What this read says replaces what an earlier one said of these ids.
                let these: std::collections::HashSet<i64> = ids.iter().copied().collect();
                self.joined.retain(|id, _| !these.contains(id));
                self.joined.extend(counts);
                self.various.retain(|id| !these.contains(id));
                self.various.extend(various);
                Rows::Albums(kept)
            }
            other => other,
        };
        let Some(page) = self.pages.get_mut(&visit) else { return };
        page.rows = rows;
        page.albums.clear();
        page.tracks.clear();
        page.cursor = page.cursor.min(page.rows.len().saturating_sub(1));
        page.settle(1);
    }

    /// The library changed underneath: every page is read again, in place.
    fn reload(&mut self) {
        self.every_album = None;
        self.torn = None;
        self.marks = None;
        let active = self.tabs.visit();
        self.pages.retain(|visit, _| *visit == active);
        self.pages.entry(active).or_default();
        self.read_page(active, self.tabs.current());
    }

    /// The row at `at`, read from the library when it is not at hand.
    // A page of rows is only put in once it was read, which an entry cannot say.
    #[allow(clippy::map_entry)]
    pub fn item(&mut self, at: usize) -> Option<Item> {
        let App { api, queue, pages, tabs, .. } = self;
        let page = match queue {
            Some(queue) => queue,
            None => pages.get_mut(&tabs.visit())?,
        };
        match &page.rows {
            Rows::Loading | Rows::Failed(_) => None,
            Rows::Artists(artists) => artists.get(at).cloned().map(Item::Artist),
            Rows::Mixed(items) => items.get(at).cloned(),
            Rows::Albums(ids) => {
                let (slot, from) = (at / PAGE, at / PAGE * PAGE);
                if !page.albums.contains_key(&slot) {
                    let wanted = ids.get(from..(from + PAGE).min(ids.len()))?;
                    page.albums.insert(slot, api.albums_by_ids(wanted));
                }
                let id = ids.get(at)?;
                let mut album = page.albums[&slot].iter().find(|album| album.id == *id).cloned()?;
                if self.various.contains(id) {
                    album.artist = crate::copies::VARIOUS_ARTISTS.to_string();
                } else if let Some(rows) = self.joined.get(id) {
                    // Said on the row: the page shows each of them.
                    album.artist = crate::copies::with_count(&album.artist, *rows);
                }
                Some(Item::Album(album))
            }
            Rows::Tracks(ids) => {
                let (slot, from) = (at / PAGE, at / PAGE * PAGE);
                if !page.tracks.contains_key(&slot) {
                    let wanted = ids.get(from..(from + PAGE).min(ids.len()))?;
                    page.tracks.insert(slot, api.track_rows(wanted));
                }
                page.tracks[&slot].get(at - from)?.clone().map(|row| Item::Track { row, key: String::new() })
            }
        }
    }

    // --- editions ----------------------------------------------------------

    /// Every edition of a record, best first: those Chilpa keeps apart, and
    /// those that share a folder. Each is (record id, part, rows).
    fn editions_of(&mut self, album: i64) -> Vec<(i64, usize, Vec<chilpa_api::TrackRow>)> {
        let mut ids = vec![album];
        self.more_folders = 0;
        if album > 0 {
            if let Some(page) = self.api.reader().and_then(|reader| reader.album_page_with_credits(album, false, false)) {
                let versions: Vec<i64> = page.versions.iter().map(|v| v.id).collect();
                if !versions.is_empty() {
                    ids = versions;
                }
            }
        }
        // The rows of the same record in other folders: same artist and title.
        if let Some(this) = self.api.album(album).filter(|_| album > 0) {
            let key = crate::copies::key(&this.artist, &this.title);
            if !key.is_empty() {
                // By the same name as the list joins by, whatever the spelling of the artist.
                // Read once and kept until the library changes.
                if self.every_album.is_none() {
                    let order = self.api.album_order();
                    let every = self.api.reader().map(|reader| reader.albums_view(&order, "", "", &Filter::default()).ids).unwrap_or_default();
                    self.every_album = Some(crate::copies::read_in_chunks(&every, |chunk| self.api.albums_by_ids(chunk)));
                }
                let albums = self.every_album.as_deref().unwrap_or_default();
                let (all, dropped) = crate::copies::siblings(ids, crate::copies::same_record(albums, &key));
                (ids, self.more_folders) = (all, dropped);
            }
            // A compilation the server tore into one album for each artist: its parts are the record.
            if self.torn.is_none() && self.every_album.is_some() {
                let every = self.every_album.take().unwrap_or_default();
                self.torn = Some(crate::copies::compilation_parts(&every, |id| self.api.album_track_rows(id)));
                self.every_album = Some(every);
            }
            let parts = crate::copies::parts_with(self.torn.as_deref().unwrap_or_default(), album);
            if !parts.is_empty() {
                ids = parts;
            }
        }
        let mut found = Vec::new();
        for id in ids {
            let mut rows = self.api.album_track_rows(id);
            // The file that holds the whole disc is the disc again: not played after it, but a line of its own.
            let lengths: Vec<u64> = rows.iter().map(|row| row.duration_ms).collect();
            let whole_file = crate::copies::whole_disc_file(&lengths).map(|at| rows.remove(at));
            if rows.is_empty() {
                continue;
            }
            let songs: Vec<Song> = rows.iter().map(Song::of).collect();
            for (part, members) in editions::split(&songs).into_iter().enumerate() {
                found.push((id, part, members.into_iter().map(|at| rows[at].clone()).collect()));
            }
            // Left out of the copy, but not lost: a line of its own that plays it.
            if let Some(row) = whole_file {
                found.push((id, WHOLE_DISC, vec![row]));
            }
        }
        found
    }

    /// The rows of a record's page: its tracks when it has one edition, a
    /// line for each when it has several, and the tracks of one edition
    /// when the key names it ("ed:record:part").
    fn album_items(&mut self, album: i64, key: &str) -> Vec<Item> {
        let wanted = key.strip_prefix("ed:").and_then(|k| k.split_once(':')).and_then(|(id, part)| Some((id.parse::<i64>().ok()?, part.parse::<usize>().ok()?)));
        let all = self.editions_of(wanted.map_or(album, |(id, _)| id));
        let all: Vec<_> = all.into_iter().filter(|(id, ..)| wanted.is_none_or(|(want, _)| *id == want)).collect();
        let shown = match wanted {
            Some((_, part)) => all.into_iter().find(|(_, p, _)| *p == part).into_iter().collect(),
            None => all,
        };
        if wanted.is_none() && shown.len() > 1 {
            let note = crate::copies::more_note(self.more_folders).map(Item::Heading);
            let lines = shown.iter().map(|(id, part, rows)| {
                let songs: Vec<Song> = rows.iter().map(Song::of).collect();
                let all: Vec<usize> = (0..songs.len()).collect();
                let ms: u64 = rows.iter().map(|row| row.duration_ms).sum();
                let label = if *part == WHOLE_DISC { "whole disc in one file".to_string() } else { editions::label(&songs, &all) };
                Item::Edition { album_id: *id, part: *part, label, detail: clock(ms) }
            }).chain(note).collect();
            return lines;
        }
        let Some((id, _, rows)) = shown.into_iter().next() else { return Vec::new() };
        let keep: std::collections::HashSet<String> = rows.iter().map(|row| row.path.clone()).collect();
        let mut items = Vec::new();
        let mut header: Option<Item> = None;
        for entry in self.api.album_track_entries(id) {
            match item(entry, String::new()) {
                Item::Track { row, key } if keep.contains(&row.path) => {
                    items.extend(header.take());
                    items.push(Item::Track { row, key });
                }
                Item::Track { .. } => {}
                heading => header = Some(heading),
            }
        }
        items
    }

    fn go(&mut self, to: Route) {
        self.queue = None;
        self.tabs.go(to);
        self.load();
    }

    /// The cover beside the list: of the row under the cursor, of the page's
    /// record or artist, or of what plays when the queue is open.
    pub fn beside(&mut self) -> (String, String, String) {
        if self.queue.is_some() || self.lyrics {
            return (self.now.artwork.clone(), self.now.album.clone(), self.now.artist.clone());
        }
        let at = self.tabs.current();
        if at.screen == Screen::Album {
            if let Some(album) = self.api.album(at.id) {
                return (album.artwork_path, album.title, album.artist);
            }
        }
        let cursor = self.page().cursor;
        match self.item(cursor) {
            Some(Item::Album(album)) => (album.artwork_path, album.title, album.artist),
            Some(Item::Artist(artist)) => (artist.artwork_path, artist.name, String::new()),
            Some(Item::Track { row, .. }) => (row.artwork_path, row.album, row.artist),
            _ => Default::default(),
        }
    }

    pub fn favorite(&mut self, id: i64) -> bool {
        if self.marks.is_none() {
            self.marks = self.api.marks();
        }
        self.marks.as_ref().is_some_and(|marks| marks.favorite("track", &id.to_string()))
    }

    // --- time ------------------------------------------------------------

    /// Collects what happened since the last one. True when something that
    /// is drawn changed.
    pub fn tick(&mut self) -> bool {
        let before = (self.now.clone(), self.verdict.clone(), self.volume.clone(), self.lyric_at, self.scan.clone(), self.device.clone(), self.notice.clone());
        let lyrics_seen = self.lyrics_seen;
        let now = chilpa_api::playback_view::PlaybackView::read(self.api.poll(), lyrics_seen);
        let moved = (now.index, now.queue_len, now.path != self.now.path) != (self.now.index, self.now.count, false);
        self.now = Playing {
            source: now.quality.long(),
            path: now.path,
            title: now.title,
            artist: now.artist,
            album: now.album,
            artwork: now.artwork_path,
            playing: now.playing,
            paused: now.paused,
            live: now.live,
            // Whole seconds: nothing finer is drawn.
            seconds: now.seconds.floor(),
            total: now.total_seconds.floor(),
            output: now.format,
            bit_perfect: now.bit_perfect,
            index: now.index,
            count: now.queue_len,
            error: now.error,
        };
        self.lyric_at = now.lyrics_line;
        let mut changed = false;
        if now.lyrics_revision != lyrics_seen {
            self.lyrics_seen = now.lyrics_revision;
            self.lyric_lines = now.lyrics;
            changed = true;
        }
        let path: Value = serde_json::from_str(&self.api.audio_signal_path()).unwrap_or_default();
        let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
        self.verdict = Verdict { status: text(&path["status"]), summary: text(&path["summary"]), processing: text(&path["stages"][1]["value"]) };

        if self.api.outputs_changed() || self.api.outputs_revision() != self.outputs_seen {
            self.outputs_seen = self.api.outputs_revision();
            self.device = self.api.output_route();
        }
        if self.api.volume_revision() != self.volume_seen || moved {
            self.volume_seen = self.api.volume_revision();
            self.volume = self.api.player_volume();
        }
        if self.api.scan_revision() != self.scan_seen || self.api.scan_status().running {
            self.scan_seen = self.api.scan_revision();
            let status = self.api.scan_status();
            let (running, error, read, unchanged) = (status.running, status.error.clone(), status.summary.read, status.summary.unchanged);
            self.scan = if running {
                format!("Scanning {}/{}", status.done, status.total.max(status.found))
            } else {
                error.clone()
            };
            // The end of a scan is said in words, as a sentence a screen reader reads whole, and the
            // change is drawn without a key.
            if let (false, Some(folder)) = (running, self.reading.take_if(|_| !running)) {
                self.notice = if error.is_empty() {
                    format!("Finished reading {}: {read} files read, {unchanged} unchanged", folder.display())
                } else {
                    format!("Reading {} stopped: {error}", folder.display())
                };
            }
        }
        if self.api.library_changed() {
            self.reload();
            changed = true;
        }
        if self.api.artwork_rev() != self.art_revision {
            self.art_revision = self.api.artwork_rev();
            self.gallery.renew(self.terminal.art.clone());
        }
        if self.api.search_changed() {
            self.show_hits();
            changed = true;
        }
        if moved && self.queue.is_some() {
            self.read_queue();
            changed = true;
        }
        while let Some(asked) = self.api.window_request() {
            use chilpa_api::WindowRequest::{Quit, QuitAsked};
            // There is no window to raise or hide.
            self.quit |= matches!(asked, Quit | QuitAsked);
        }
        while let Ok((visit, rows)) = self.told.try_recv() {
            self.fill(visit, rows);
            self.show_hits();
            changed = true;
        }
        changed |= self.reach_tick();
        changed |= self.gallery.collect();
        changed || before != (self.now.clone(), self.verdict.clone(), self.volume.clone(), self.lyric_at, self.scan.clone(), self.device.clone(), self.notice.clone())
    }

    /// Whether something is on its way that should not wait for a slow tick.
    pub fn busy(&self) -> bool {
        self.gallery.waiting() || matches!(self.pages.get(&self.tabs.visit()).map(|p| &p.rows), Some(Rows::Loading))
    }

    /// What the plugins found, under what the library did.
    fn show_hits(&mut self) {
        if self.tabs.current().screen != Screen::Search {
            return;
        }
        // A native source's results are the rows Chilpa's window reads; the
        // older kinds (radio, worker and wasm plugins) are the hits.
        let native: Vec<Item> = self.api.source_found_rows("all").into_iter().filter_map(|row| {
            let chilpa_api::FoundRow::Remote(r) = &row else { return None };
            if r.item.is_none() || !matches!(r.entity.as_str(), "track" | "album" | "playlist") {
                return None;
            }
            let kind = match r.entity.as_str() { "album" => "Album", "playlist" => "Playlist", _ => "" };
            let detail = [kind, r.detail.as_str(), r.name.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
            let (title, playable) = (r.title.clone(), !r.no_audio);
            Some(Item::Source { title, detail, playable, row })
        }).collect();
        let natives: Vec<&str> = native.iter().filter_map(|i| match i { Item::Source { row: chilpa_api::FoundRow::Remote(r), .. } => Some(r.source.as_str()), _ => None }).collect();
        let mut hits: Vec<Item> = self.api.found().iter().enumerate().filter(|(_, hit)| hit.source != "local" && !natives.contains(&hit.source.as_str()))
            .map(|(at, hit)| Item::Hit { at, title: hit.title.clone(), detail: format!("{} · {}", hit.artist, hit.source_name), playable: hit.playable })
            .collect();
        hits.extend(native);
        if let Some(Page { rows: Rows::Mixed(items), .. }) = self.pages.get_mut(&self.tabs.visit()) {
            items.retain(|item| !matches!(item, Item::Hit { .. } | Item::Source { .. }) && !matches!(item, Item::Heading(name) if name == "Sources"));
            if !hits.is_empty() {
                items.push(Item::Heading("Sources".into()));
                items.extend(hits);
            }
        }
    }

    fn read_queue(&mut self) {
        let (rows, keys) = self.api.listen_rows(self.api.listen_selected(), "", true);
        let items: Vec<Item> = rows.into_iter().zip(keys).map(|(entry, key)| item(entry, key)).collect();
        let playing = self.api.listen_playing_key();
        let first = self.queue.is_none();
        let page = self.queue.get_or_insert_with(Page::default);
        if first {
            page.cursor = items.iter().position(|i| matches!(i, Item::Track { key, .. } if *key == playing)).unwrap_or(0);
        }
        page.cursor = page.cursor.min(items.len().saturating_sub(1));
        page.rows = Rows::Mixed(items);
        page.settle(1);
    }

    // --- keys ------------------------------------------------------------

    pub fn key(&mut self, event: KeyEvent) {
        if self.command.is_some() {
            return self.type_command(event);
        }
        let pending_z = std::mem::take(&mut self.pending_z);
        let plain = event.modifiers.is_empty();
        // Escape goes back when nothing else is open; the facade's own
        // meaning (closing what is open) is run first.
        if event.code == KeyCode::Esc && plain {
            return self.back_or_close();
        }
        let scope = if self.immersive { Scope::Immersive } else { Scope::Window };
        let mut pressed = self.pressed(scope, &event);
        if pressed == Pressed::Pass && !self.every_key {
            if let Some(other) = keys::same_byte(&event) {
                pressed = self.pressed(scope, &other);
            }
        }
        match pressed {
            Pressed::Run(action) => {
                self.notice.clear();
                for _ in 0..self.api.key_repeat() {
                    self.run(action, &Value::Null);
                }
            }
            Pressed::Taken => {}
            Pressed::Pass if event.code == KeyCode::Char('c') && event.modifiers == KeyModifiers::CONTROL => {
                // The key itself is nobody's: a second one within two
                // seconds leaves, as in any program that takes it.
                if self.ctrl_c.is_some_and(|at| at.elapsed() < Duration::from_secs(2)) {
                    self.quit = true;
                } else {
                    self.ctrl_c = Some(Instant::now());
                    self.notice = format!("Press Ctrl+C again to quit, or {} or :q", self.api.shortcut_shown("nav.quit"));
                }
            }
            Pressed::Pass => self.extra_key(&event, pending_z),
        }
    }

    /// The keys every list answers to whatever the keymap, when the keymap
    /// has no use of its own for them. Never written into Chilpa's keymap.
    fn extra_key(&mut self, event: &KeyEvent, pending_z: bool) {
        let plain = event.modifiers.is_empty();
        let list = |app: &mut App, step: &str| {
            app.notice.clear();
            app.run(&format!("list.{step}"), &Value::Null);
        };
        match event.code {
            KeyCode::Up if plain => list(self, "up"),
            KeyCode::Down if plain => list(self, "down"),
            KeyCode::PageUp if plain => list(self, "pageUp"),
            KeyCode::PageDown if plain => list(self, "pageDown"),
            KeyCode::Home if plain => list(self, "first"),
            KeyCode::End if plain => list(self, "last"),
            KeyCode::Enter if plain => list(self, "play"),
            KeyCode::Right if plain => list(self, "play"),
            KeyCode::Left | KeyCode::Backspace if plain => self.back_or_close(),
            KeyCode::Tab if plain => self.group(1),
            KeyCode::BackTab => self.group(-1),
            KeyCode::Char('Z') => {
                if pending_z {
                    self.quit = true;
                } else {
                    self.pending_z = true;
                }
            }
            _ => {}
        }
    }

    /// Closes what is open over the page; with nothing open, goes back one page.
    fn back_or_close(&mut self) {
        if self.menu.is_some() || self.sheet.is_some() || self.queue.is_some() || self.immersive {
            self.run("ui.escape", &Value::Null);
        } else {
            self.run("nav.back", &Value::Null);
        }
    }

    /// To the first row of the next group (artists, albums, tracks, an
    /// edition's record), or the previous one.
    fn group(&mut self, by: isize) {
        let page = self.page();
        let Rows::Mixed(items) = &page.rows else { return };
        let heads: Vec<usize> = items.iter().enumerate().filter(|(_, i)| matches!(i, Item::Heading(_))).map(|(at, _)| at).collect();
        let target = if by > 0 {
            heads.iter().copied().find(|&h| h > page.cursor)
        } else {
            heads.iter().copied().rev().find(|&h| h + 1 < page.cursor)
        };
        if let Some(head) = target {
            page.move_to(head, 1);
        }
    }

    fn pressed
(&mut self, scope: Scope, event: &KeyEvent) -> Pressed {
        match keys::to_qt(event) {
            Some(key) => self.api.key_pressed_in(scope, key.key, key.modifiers, &key.text, false),
            None => Pressed::Pass,
        }
    }

    /// Does an action by the name the facade gives it. `args` is what the
    /// command line adds, or null.
    pub fn run(&mut self, action: &str, args: &Value) {
        let argument = args["argument"].as_str();
        if let Some(step) = action.strip_prefix("list.") {
            return self.list(step);
        }
        match action {
            "commands.open" => self.open_command(""),
            "commands.refresh" => {}
            "search.next" => self.step_result(1),
            "search.previous" => self.step_result(-1),
            "playback.play" => {
                if self.now.paused {
                    self.api.set_paused(false);
                } else if !self.now.playing {
                    self.api.listen_command("play", "", "");
                }
            }
            "playback.pause" => {
                if self.now.playing && !self.now.paused {
                    self.api.set_paused(true);
                }
            }
            "playback.toggle" => self.api.set_paused(self.now.playing && !self.now.paused),
            "playback.seek" => {
                let from = if args["relative"] == true { self.api.now_playing().seconds } else { 0.0 };
                self.api.seek((from + args["value"].as_f64().unwrap_or(0.0)).max(0.0));
            }
            "playback.volume" => {
                let from = if args["relative"] == true { f64::from(self.volume.percent) } else { 0.0 };
                self.set_volume(from + args["value"].as_f64().unwrap_or(0.0));
            }
            "playback.volumeUp" => self.set_volume(f64::from(self.volume.percent) + 5.0),
            "playback.volumeDown" => self.set_volume(f64::from(self.volume.percent) - 5.0),
            "playback.mute" => {
                if self.volume.locked {
                    self.notice = self.volume.why.clone();
                } else {
                    self.api.set_player_muted(!self.volume.muted);
                    self.volume = self.api.player_volume();
                }
            }
            "playback.sleep" => {
                self.api.sleep_in_minutes(argument.and_then(|a| a.parse().ok()).unwrap_or(0));
                self.notice = self.api.sleep_left();
            }
            "playback.loop" => {}
            "playback.next" => self.api.next_track(),
            "playback.prev" => {
                let (device, exact) = self.api.chosen_output();
                self.api.back_pressed(&device, exact);
            }
            "playback.shuffle" => {
                self.api.set_shuffle(!self.shuffle);
                self.shuffle = self.api.shuffle();
            }
            "playback.repeat" => {
                self.api.set_repeat(match self.repeat {
                    Repeat::Off => Repeat::All,
                    Repeat::All => Repeat::One,
                    Repeat::One => Repeat::Off,
                });
                self.repeat = self.api.repeat();
            }
            "playback.favorite" => {
                self.api.like_playing();
                self.marks = None;
            }
            "playback.seekForward" | "focus.seekForward" => self.nudge(5.0),
            "playback.seekBack" | "focus.seekBack" => self.nudge(-5.0),
            "focus.seekForwardLong" => self.nudge(10.0),
            "focus.seekBackLong" => self.nudge(-10.0),
            "settings.set" => self.set(args["key"].as_str().unwrap_or_default(), argument.unwrap_or_default()),
            "library.filter" => self.apply_filter(argument.unwrap_or_default()),
            "nav.go" => match argument.unwrap_or_default() {
                "album" => {
                    let id = self.api.now_playing().album_id;
                    self.go(route(Screen::Album, id, ""));
                }
                "artist" => self.go(route(Screen::Artist, 0, &self.now.artist.clone())),
                "settings" => self.go(Route::of(Screen::Settings)),
                _ => self.go(Route::of(Screen::Albums)),
            },
            "nav.back" | "nav.forward" => {
                self.queue = None;
                if action == "nav.back" { self.tabs.back() } else { self.tabs.forward() }
                self.load();
            }
            "nav.search" => match argument {
                Some(text) => {
                    let target = args["target"].as_str().filter(|t| !t.is_empty()).unwrap_or("all");
                    self.go(route(Screen::Search, 0, &format!("{target} {text}")));
                }
                None => self.open_command("search "),
            },
            "nav.settings" => self.go(Route::of(Screen::Settings)),
            "nav.newTab" => {
                self.tabs.open(Route::of(Screen::Albums));
                self.load();
            }
            "nav.closeTab" => {
                let at = self.tabs.active();
                self.tabs.close(at);
                self.load();
            }
            "nav.nextTab" | "nav.previousTab" => {
                self.queue = None;
                self.tabs.step(if action == "nav.nextTab" { 1 } else { -1 });
                self.load();
            }
            "queue.next" | "queue.previous" => {
                self.api.listen_command(if action == "queue.next" { "next" } else { "previous" }, "", "");
                self.read_queue();
            }
            "nav.quit" => self.quit = true,
            "ui.queue" => {
                let target = args["target"].as_str().unwrap_or_default().to_string();
                match argument {
                    Some("clear") => self.api.listen_command("clear", &target, ""),
                    Some(save) if save.starts_with("save ") => {
                        let name = save[5..].trim().trim_matches(['"', '\'']).to_string();
                        self.api.listen_command("saveNamed", &target, &name);
                    }
                    None if self.queue.is_some() => {
                        self.queue = None;
                        return;
                    }
                    _ => {}
                }
                self.read_queue();
            }
            "ui.lyrics" => self.lyrics = !self.lyrics,
            "ui.focusMode" => self.immersive = !self.immersive,
            "ui.showShortcuts" => self.show_keys(),
            "ui.escape" => {
                if self.menu.take().is_none() && self.sheet.take().is_none() {
                    if self.immersive { self.immersive = false } else { self.queue = None }
                }
            }
            other => self.notice = format!("{} is not in the console version", self.action_label(other)),
        }
    }

    fn action_label(&mut self, id: &str) -> String {
        key_rows(&self.api.keys_json()).into_iter().find(|row| row.id == id).map_or_else(|| id.to_string(), |row| row.label)
    }

    fn nudge(&mut self, by: f64) {
        let (at, end) = { let now = self.api.now_playing(); (now.seconds, now.total_seconds) };
        if end > 0.0 {
            self.api.seek((at + by).clamp(0.0, end));
        }
    }

    fn set_volume(&mut self, percent: f64) {
        if self.volume.locked {
            self.notice = self.volume.why.clone();
            return;
        }
        self.api.set_player_volume(percent.clamp(0.0, 100.0) as u8);
        self.volume = self.api.player_volume();
    }

    /// `:set`, which the facade checks and leaves to the frontend. Most keys
    /// go to `adjust`; the engine's own have a method each, and which is
    /// which is only written in the desktop's `settings_page.rs`.
    fn set(&mut self, key: &str, value: &str) {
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
            _ if key.starts_with("appearance.") => api.remember_preference(key, value),
            _ => {
                if !api.adjust(key, value) {
                    self.notice = format!("{key} cannot be changed from the console version");
                }
            }
        }
        self.outputs_seen = u64::MAX;
        self.volume_seen = u64::MAX;
    }

    fn apply_filter(&mut self, text: &str) {
        let named = self.api.query_with_names(text);
        match chilpa_api::library_query::read(&named) {
            Err(why) => self.notice = why,
            Ok(query) => {
                self.filter.query = query;
                self.filter_text = text.trim().to_string();
                self.pages.clear();
                self.go(Route::of(Screen::Albums));
                self.load();
            }
        }
    }

    // --- lists -----------------------------------------------------------

    pub(crate) fn list(&mut self, step: &str) {
        let half = (self.room / 2).max(1);
        let full = self.room.saturating_sub(1).max(1);
        let room = self.room;
        if let Some(sheet) = &mut self.sheet {
            sheet.top = match step {
                "down" => sheet.top + 1,
                "up" => sheet.top.saturating_sub(1),
                "halfDown" => sheet.top + half,
                "halfUp" => sheet.top.saturating_sub(half),
                "pageDown" => sheet.top + room.saturating_sub(1).max(1),
                "pageUp" => sheet.top.saturating_sub(room.saturating_sub(1).max(1)),
                "first" => 0,
                "last" => sheet.lines.len(),
                _ => sheet.top,
            }
            .min(sheet.lines.len().saturating_sub(1));
            return;
        }
        if self.menu.is_some() {
            return self.menu_step(step);
        }
        let page = self.page();
        let last = page.rows.len().saturating_sub(1);
        match step {
            "down" => page.move_to(page.cursor + 1, 1),
            "up" => page.move_to(page.cursor.saturating_sub(1), -1),
            "halfDown" => page.move_to((page.cursor + half).min(last), 1),
            "halfUp" => page.move_to(page.cursor.saturating_sub(half), -1),
            "pageDown" => page.move_to((page.cursor + full).min(last), 1),
            "pageUp" => page.move_to(page.cursor.saturating_sub(full), -1),
            "first" => page.move_to(0, 1),
            "last" => page.move_to(last, -1),
            "play" => self.open_row(),
            "queue" => {
                let paths = self.chosen_paths();
                if !paths.is_empty() {
                    if self.hold(&paths, crate::reach::Again::Queue) {
                        return;
                    }
                    self.api.enqueue_here(&paths);
                    self.notice = format!("Added to the queue: {}", paths.len());
                    if self.queue.is_some() {
                        self.read_queue();
                    }
                }
            }
            "favorite" => {
                let cursor = self.page().cursor;
                if let Some(Item::Track { row, .. }) = self.item(cursor) {
                    let on = !self.favorite(row.id);
                    self.api.set_favorite("track", &row.id.to_string(), on);
                    self.marks = None;
                }
            }
            "menu" => self.open_menu(),
            _ => {}
        }
    }

    fn step_result(&mut self, by: isize) {
        if self.tabs.current().screen != Screen::Search {
            return;
        }
        self.list(if by > 0 { "down" } else { "up" });
    }

    /// Enter: a record or an artist opens, a track plays with what is
    /// around it as the queue.
    fn open_row(&mut self) {
        let cursor = self.page().cursor;
        let Some(item) = self.item(cursor) else { return };
        if self.hold_row(&item) {
            return;
        }
        match item {
            Item::Heading(_) => {}
            Item::Album(album) => self.go(route(Screen::Album, album.id, "")),
            Item::Edition { album_id, part, .. } => self.go(route(Screen::Album, album_id, &format!("ed:{album_id}:{part}"))),
            Item::Artist(artist) => self.go(route(Screen::Artist, 0, &artist.name)),
            Item::Source { row, playable, .. } => {
                if !playable {
                    self.notice = "That source does not deliver audio".into();
                    return;
                }
                let act = if matches!(&row, chilpa_api::FoundRow::Remote(r) if r.collection) { "open" } else { "play" };
                // An album or a playlist opens its page; a song plays. Whatever else
                // the row leads to (an artist, a source's own page) has no place here yet.
                if let chilpa_api::Leads::Screen("album" | "playlist", id) = self.api.act_on_found(&[row], 0, act) {
                    self.go(route(Screen::Album, id, ""));
                }
            }
            Item::Hit { at, playable, .. } => {
                if playable {
                    let (device, exact) = self.api.chosen_output();
                    self.api.play_hit(at, &device, exact);
                }
            }
            Item::Track { key, .. } if !key.is_empty() => {
                self.api.listen_row_action(&key, "play", "");
            }
            Item::Track { .. } => {
                let in_search = self.tabs.current().screen == Screen::Search;
                let (paths, start) = match &self.page().rows {
                    Rows::Tracks(ids) => {
                        let ids = ids.clone();
                        match self.api.reader() {
                            Some(reader) => reader.paths_with_start(&ids, cursor),
                            None => return,
                        }
                    }
                    Rows::Mixed(items) => {
                        // In a search the songs of the record the row is
                        // under; on a record's page the whole edition.
                        let (from, to) = if in_search {
                            let from = items[..=cursor.min(items.len() - 1)].iter().rposition(|i| matches!(i, Item::Heading(_))).map_or(0, |h| h + 1);
                            let to = items[from..].iter().position(|i| matches!(i, Item::Heading(_))).map_or(items.len(), |h| from + h);
                            (from, to)
                        } else {
                            (0, items.len())
                        };
                        let tracks: Vec<(usize, String)> = items.iter().enumerate().skip(from).take(to - from)
                            .filter_map(|(at, item)| match item { Item::Track { row, .. } => Some((at, row.path.clone())), _ => None }).collect();
                        let start = tracks.iter().position(|(at, _)| *at == cursor);
                        (tracks.into_iter().map(|(_, path)| path).collect(), start)
                    }
                    _ => return,
                };
                if let Some(start) = start {
                    self.api.play_from(&paths, start);
                }
            }
        }
    }

    pub(crate) fn chosen_paths(&mut self) -> Vec<String> {
        let cursor = self.page().cursor;
        match self.item(cursor) {
            Some(Item::Track { row, .. }) => vec![row.path],
            Some(Item::Album(album)) => self.best_edition(album.id),
            Some(Item::Edition { album_id, part, .. }) => {
                let all = self.editions_of(album_id);
                all.into_iter().find(|(id, p, _)| *id == album_id && *p == part).map(|(_, _, rows)| rows.into_iter().map(|r| r.path).collect()).unwrap_or_default()
            }
            Some(Item::Artist(artist)) => {
                let ids: Vec<i64> = self.api.artist_albums(&artist.name).iter().map(|a| a.id).collect();
                ids.into_iter().flat_map(|id| self.best_edition(id)).collect()
            }
            _ => Vec::new(),
        }
    }

    /// The files of the best edition of a record, which is what a record
    /// stands for when it is played or queued as a whole.
    fn best_edition(&mut self, album: i64) -> Vec<String> {
        self.editions_of(album).into_iter().next().map(|(_, _, rows)| rows.into_iter().map(|r| r.path).collect()).unwrap_or_default()
    }

    // --- the track's menu -------------------------------------------------

    fn open_menu(&mut self) {
        let cursor = self.page().cursor;
        let Some(Item::Track { row, key }) = self.item(cursor) else { return };
        let entries = if key.is_empty() {
            chilpa_api::track_menu(chilpa_api::TrackMenuContext {
                count: 1,
                album: row.album_id != 0,
                artist: !row.artist.is_empty(),
                unavailable: !row.available,
                ..Default::default()
            })
        } else {
            self.api.listen_menu(&key)
        };
        // Only what this window can do: the rest needs its own pages.
        let can = ["play", "queue", "next", "later", "album", "artist"];
        let entries: Vec<(String, String)> = entries.iter()
            .filter_map(|e| Some((e["act"].as_str()?.to_string(), e["text"].as_str()?.to_string())))
            .filter(|(act, _)| can.contains(&act.as_str()) || act.starts_with("listen:"))
            .collect();
        if !entries.is_empty() {
            let path = if key.is_empty() { row.path } else { key };
            self.menu = Some(Menu { entries, cursor: 0, path, album_id: row.album_id, artist: row.artist });
        }
    }

    fn menu_step(&mut self, step: &str) {
        let Some(menu) = &mut self.menu else { return };
        let last = menu.entries.len() - 1;
        match step {
            "down" => menu.cursor = (menu.cursor + 1).min(last),
            "up" => menu.cursor = menu.cursor.saturating_sub(1),
            "first" => menu.cursor = 0,
            "pageUp" => menu.cursor = 0,
            "pageDown" => menu.cursor = last,
            "last" => menu.cursor = last,
            "play" => {
                let Some(menu) = self.menu.take() else { return };
                let (act, _) = &menu.entries[menu.cursor];
                let paths = [menu.path.clone()];
                match act.as_str() {
                    "play" if self.queue.is_some() => { self.api.listen_row_action(&menu.path, "play", ""); }
                    "play" => self.api.play_from(&paths, 0),
                    "queue" => self.api.enqueue_here(&paths),
                    "next" => self.api.play_next_here(&paths),
                    "later" => { self.api.play_later_here(&paths, ""); }
                    "album" => self.go(route(Screen::Album, menu.album_id, "")),
                    "artist" => self.go(route(Screen::Artist, 0, &menu.artist)),
                    act => {
                        self.api.listen_row_action(&menu.path, act.trim_start_matches("listen:"), "");
                        self.read_queue();
                    }
                }
            }
            _ => {}
        }
    }

    // --- the command line --------------------------------------------------

    fn open_command(&mut self, initial: &str) {
        let history: Vec<String> = serde_json::from_str(&self.api.command_history_json()).unwrap_or_default();
        self.sheet = None;
        self.command = Some(CommandLine { text: initial.to_string(), at: initial.len(), history_at: history.len(), history, ..Default::default() });
        self.complete();
    }

    fn complete(&mut self) {
        let Some(line) = &mut self.command else { return };
        line.error.clear();
        line.choice = None;
        let mut choices: Vec<String> = serde_json::from_str(&self.api.command_complete_json(&line.text)).unwrap_or_default();
        // The window's own words: Chilpa's :q closes a tab and :qa leaves.
        let typed = line.text.trim_start();
        choices.retain(|c| !matches!(c.trim(), "q" | "qa"));
        for own in OWN_COMMANDS {
            if own.starts_with(typed) && !choices.iter().any(|c| c == own) {
                choices.push((*own).to_string());
            }
        }
        line.choices = choices;
    }

    /// The keys of a text field, as the desktop's command bar has them.
    fn type_command(&mut self, event: KeyEvent) {
        let Some(line) = &mut self.command else { return };
        let before = |line: &CommandLine| line.text[..line.at].char_indices().next_back().map_or(0, |(i, _)| i);
        let after = |line: &CommandLine| line.text[line.at..].chars().next().map_or(line.at, |c| line.at + c.len_utf8());
        let mut edited = false;
        match event.code {
            KeyCode::Esc => {
                self.command = None;
                return;
            }
            KeyCode::Enter => return self.submit(),
            KeyCode::Tab | KeyCode::BackTab => {
                let count = line.choices.len();
                if count > 0 {
                    let back = event.code == KeyCode::BackTab;
                    let next = match line.choice {
                        None if back => count - 1,
                        None => 0,
                        Some(at) => (at + if back { count - 1 } else { 1 }) % count,
                    };
                    line.choice = Some(next);
                    line.text = line.choices[next].clone();
                    line.at = line.text.len();
                }
            }
            KeyCode::Up | KeyCode::Down => {
                if line.history_at == line.history.len() {
                    line.draft = line.text.clone();
                }
                line.history_at = if event.code == KeyCode::Up { line.history_at.saturating_sub(1) } else { (line.history_at + 1).min(line.history.len()) };
                line.text = line.history.get(line.history_at).unwrap_or(&line.draft).trim_start_matches(':').to_string();
                line.at = line.text.len();
            }
            KeyCode::Left => line.at = before(line),
            KeyCode::Right => line.at = after(line),
            KeyCode::Home => line.at = 0,
            KeyCode::End => line.at = line.text.len(),
            KeyCode::Backspace => {
                let from = before(line);
                line.text.replace_range(from..line.at, "");
                line.at = from;
                edited = true;
            }
            KeyCode::Delete => {
                let to = after(line);
                line.text.replace_range(line.at..to, "");
                edited = true;
            }
            KeyCode::Char(typed) if !event.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) => {
                line.text.insert(line.at, typed);
                line.at += typed.len_utf8();
                edited = true;
            }
            _ => {}
        }
        if edited {
            self.complete();
        }
    }

    pub fn paste(&mut self, text: &str) {
        if let Some(line) = &mut self.command {
            let text: String = text.chars().filter(|c| !c.is_control()).collect();
            line.text.insert_str(line.at, &text);
            line.at += text.len();
            self.complete();
        }
    }

    fn submit(&mut self) {
        let Some(line) = &mut self.command else { return };
        let typed = line.text.trim().trim_start_matches(':').trim().to_string();
        match self.own_command(&typed) {
            Some(Ok(())) => {
                self.command = None;
                return;
            }
            Some(Err(why)) => {
                if let Some(line) = &mut self.command {
                    line.error = why;
                }
                return;
            }
            None => {}
        }
        let Some(line) = &mut self.command else { return };
        let result: Value = serde_json::from_str(&self.api.command_line_json(&line.text)).unwrap_or_default();
        if let Some(error) = result["error"].as_str() {
            line.error = error.to_string();
            return;
        }
        self.command = None;
        let action = result["action"].as_str().unwrap_or_default().to_string();
        if action == "commands.help" {
            let mut lines: Vec<(String, String)> = result["lines"].as_array().into_iter().flatten()
                .map(|l| (l["usage"].as_str().unwrap_or_default().to_string(), l["description"].as_str().unwrap_or_default().to_string()))
                .filter(|(usage, _)| !matches!(usage.trim_start_matches(':').trim(), "q" | "qa")).collect();
            lines.extend([
                (":q :quit :q! :qa :qa! :wq :x, ZZ".to_string(), "Quit".to_string()),
                (":tabclose :tabc".to_string(), "Close the tab (Ctrl+W)".to_string()),
                (":add folder".to_string(), "Add a folder of music to the library and read it".to_string()),
                (":keyline on | off".to_string(), "Show or hide the line with the keys at the bottom".to_string()),
            ]);
            self.sheet = Some(Sheet { title: "Command help".into(), lines, top: 0 });
            return;
        }
        // An empty argument is no argument, as the desktop's bar has it for
        // everything but a filter, which it clears.
        let mut args = result;
        if args["argument"] == "" && action != "library.filter" {
            args["argument"] = Value::Null;
        }
        self.notice.clear();
        self.run(&action, &args);
    }

    /// What this window answers to itself, before the line goes to Chilpa.
    fn own_command(&mut self, typed: &str) -> Option<Result<(), String>> {
        let (word, rest) = typed.split_once(char::is_whitespace).map_or((typed, ""), |(word, rest)| (word, rest.trim()));
        match word {
            "q" | "quit" | "q!" | "qa" | "qa!" | "qall" | "wq" | "wq!" | "wqa" | "x" | "xa" | "exit" if rest.is_empty() => {
                self.quit = true;
                Some(Ok(()))
            }
            "tabclose" | "tabc" if rest.is_empty() => {
                self.run("nav.closeTab", &Value::Null);
                Some(Ok(()))
            }
            "add" => Some(self.add_folder(rest)),
            "keyline" => match rest {
                "on" | "off" => {
                    self.config.keyline = rest == "on";
                    self.config.save();
                    Some(Ok(()))
                }
                _ => Some(Err("keyline on or keyline off".into())),
            },
            _ => None,
        }
    }

    fn add_folder(&mut self, typed: &str) -> Result<(), String> {
        if typed.is_empty() {
            return Err("add needs a folder, for example :add ~/Music".into());
        }
        let typed = typed.trim_matches(['"', '\'']);
        let path = match (typed.strip_prefix("~/"), std::env::var_os("HOME")) {
            (Some(rest), Some(home)) => std::path::PathBuf::from(home).join(rest),
            _ => std::path::PathBuf::from(typed),
        };
        let path = path.canonicalize().map_err(|why| format!("{typed}: {why}"))?;
        if !path.is_dir() {
            return Err(format!("{} is not a folder", path.display()));
        }
        if !self.api.start_scan(&path) {
            return Err(self.api.now_playing().error.clone());
        }
        self.notice = format!("Reading {}", path.display());
        self.reading = Some(path);
        Ok(())
    }

    /// The keys that matter on this page, for the line at the bottom. The
    /// way to leave is on every one.
    pub fn hints(&mut self) -> String {
        let quit = format!("quit {} or :q", self.api.shortcut_shown("nav.quit").replace(" + ", "+"));
        if self.sheet.is_some() {
            return format!("↑↓ scroll · Esc close · {quit}");
        }
        if self.menu.is_some() {
            return format!("↑↓ choose · Enter do it · Esc close · {quit}");
        }
        if self.queue.is_some() {
            return format!("↑↓ move · Enter play · Esc back to the list · ? keys · {quit}");
        }
        let search = Some(self.api.shortcut_shown("nav.search")).filter(|s| !s.is_empty()).unwrap_or_else(|| "/".into());
        match self.tabs.current().screen {
            Screen::Album => format!("↑↓ move · Enter play · Esc back · {search} search · ? keys · {quit}"),
            Screen::Search => format!("↑↓ move · Enter open · Tab next group · Esc back · {search} search · ? keys · {quit}"),
            Screen::Albums | Screen::Artists | Screen::Artist | Screen::Tracks | Screen::Library => format!("↑↓ move · Enter open · {search} search · ? keys · {quit}"),
            _ => format!("Esc back · ? keys · {quit}"),
        }
    }

    /// The keys as the facade has them now, the listener's own included.
    fn show_keys(&mut self) {
        let mut lines = Vec::new();
        let mut group = String::new();
        for row in key_rows(&self.api.keys_json()) {
            // The mini player and the sidebar are other windows, and a link opens in the desktop: not here.
            if row.id.starts_with("mini.") || NOT_HERE.contains(&row.id.as_str()) || (row.shown.is_empty() && row.command.is_empty()) {
                continue;
            }
            if row.group != group {
                group = row.group.clone();
                lines.push((String::new(), group.clone()));
            }
            let mut said = row.label.clone();
            if !row.command.is_empty() {
                said = format!("{said}  {}", row.command);
            }
            if !self.every_key && !keys::plain_terminal_sends(&row.shown) {
                said.push_str("  (this terminal cannot send the key)");
            }
            lines.push((keys::typed(&row.shown), said));
        }
        self.sheet = Some(Sheet { title: "Keyboard Shortcuts".into(), lines, top: 0 });
    }
}

impl Page {
    fn move_to(&mut self, to: usize, direction: isize) {
        self.cursor = to.min(self.rows.len().saturating_sub(1));
        self.settle(direction);
    }

    /// Off a heading: on in that direction, or back when there is nothing.
    fn settle(&mut self, direction: isize) {
        let Rows::Mixed(items) = &self.rows else { return };
        let stands = |at: usize| items.get(at).is_some_and(|item| !matches!(item, Item::Heading(_)));
        for direction in [direction, -direction] {
            let mut at = self.cursor as isize;
            while at >= 0 && (at as usize) < items.len() {
                if stands(at as usize) {
                    self.cursor = at as usize;
                    return;
                }
                at += direction;
            }
        }
    }
}

fn item(entry: TrackEntry, key: String) -> Item {
    match entry {
        TrackEntry::Header(header) => Item::Heading([header.label, header.meta].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")),
        TrackEntry::Track(row) => Item::Track { row, key },
    }
}

/// Actions of the facade's table that this program does not have, and so does not list.
pub const NOT_HERE: [&str; 3] = ["ui.sidebar", "ui.openLink", "ui.miniPlayer"];

/// One line of the facade's table of keys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyRow {
    pub group: String,
    pub id: String,
    pub label: String,
    pub shown: String,
    pub command: String,
}

pub fn key_rows(document: &str) -> Vec<KeyRow> {
    let document: Value = serde_json::from_str(document).unwrap_or_default();
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    ["col1", "col2", "col3"].iter()
        .flat_map(|column| document[column].as_array().cloned().unwrap_or_default())
        .flat_map(|group| {
            let name = text(&group["label"]);
            group["rows"].as_array().cloned().unwrap_or_default().into_iter()
                .map(move |row| KeyRow { group: name.clone(), id: text(&row["id"]), label: text(&row["label"]), shown: text(&row["shortcut"]), command: text(&row["command"]) })
        })
        .collect()
}
