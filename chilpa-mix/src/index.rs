//! The library, read once: names as numbers, and for every artist which genres its songs carry.
use crate::key::{
    artist_key, clip, credits, is_no_genre, is_seasonal, leaders, norm, song_key, MAX_NAMES,
};
use crate::{Kind, Track};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// How much of a song's genre vector is its own tags; the rest is its artist's.
/// Tags of one song are coarse ("Rock"), those of an artist's songs together less so.
const OWN: f32 = 0.4;
/// More similar artists than this are not read from a plug-in.
const MAX_SIMILAR: usize = 1000;
/// An album with more artists than this says nothing about who fits whom.
const MAX_ALBUM_ARTISTS: usize = 60;

/// Names as numbers. Zero is "not known".
pub struct Names {
    map: HashMap<String, u32>,
    pub shown: Vec<String>,
}

impl Names {
    fn new() -> Self {
        Names {
            map: HashMap::from([(String::new(), 0)]),
            shown: vec![String::new()],
        }
    }

    fn add(&mut self, key: String, shown: &str) -> u32 {
        let next = self.shown.len() as u32;
        let n = *self.map.entry(key).or_insert(next);
        if n == next {
            self.shown.push(shown.trim().to_string());
        }
        n
    }

    /// Another spelling of a name that is already there.
    fn also(&mut self, key: String, n: u32) {
        self.map.entry(key).or_insert(n);
    }

    pub fn find(&self, key: &str) -> Option<u32> {
        self.map.get(key).copied().filter(|&n| n != 0)
    }
}

pub struct Row {
    pub id: i64,
    /// The first is the main one. Empty when the file names nobody.
    pub artists: Vec<u32>,
    pub album: u32,
    pub song: u32,
    pub year: u16,
    pub group: u32,
    pub composers: Vec<u32>,
    pub label: u32,
    pub kind: Kind,
    pub seasonal: bool,
    pub liked: bool,
    pub rating: u8,
    pub hours_since_played: Option<u32>,
}

impl Row {
    pub fn artist(&self) -> u32 {
        self.artists.first().copied().unwrap_or(0)
    }
}

/// Songs of one artist with the same genres; they share one vector.
pub struct Group {
    pub genres: Vec<u32>,
    /// Genre and weight, by genre, before rarity.
    pub base: Vec<(u32, f32)>,
    /// Length of the vector with rarity.
    pub norm: f32,
}

#[derive(Default)]
pub struct Artist {
    /// Genre and the share of the artist's songs that carry it, by genre.
    pub genres: Vec<(u32, f32)>,
    /// The middle one of the years of its songs, 0 when none has one.
    pub year: u16,
    pub albums: BTreeSet<u32>,
}

/// A library made ready for [`Library::mix`]. Build it once and keep it: a list
/// from it takes milliseconds. Build it again when the library changed.
pub struct Library {
    pub(crate) rows: Vec<Row>,
    pub(crate) by_id: HashMap<i64, usize>,
    pub(crate) groups: Vec<Group>,
    pub(crate) artists: Vec<Artist>,
    pub(crate) artist_names: Names,
    pub(crate) genre_names: Names,
    pub(crate) composer_names: Names,
    pub(crate) label_names: Names,
    pub(crate) album_names: Names,
    /// The artists on each album, empty when it is not a shared one.
    pub(crate) album_artists: Vec<Vec<u32>>,
    pub(crate) rarity: Vec<f32>,
    /// For each genre the sum of the squared shares over all artists.
    pub(crate) weight: Vec<f32>,
    pub(crate) composer_songs: Vec<u32>,
}

/// The logarithm to base 2 from plain multiplications, so that every machine
/// gives the same bits. For 1 and above; below that zero.
pub fn log2(x: f32) -> f32 {
    let mut x = x;
    let mut r = 0.0;
    if !x.is_finite() || x <= 1.0 {
        return 0.0;
    }
    while x >= 2.0 {
        x /= 2.0;
        r += 1.0;
    }
    let mut bit = 0.5;
    for _ in 0..16 {
        x *= x;
        if x >= 2.0 {
            x /= 2.0;
            r += bit;
        }
        bit /= 2.0;
    }
    r
}

impl Library {
    pub fn new(tracks: &[Track]) -> Self {
        let (mut artist_names, mut genre_names, mut composer_names) =
            (Names::new(), Names::new(), Names::new());
        let (mut label_names, mut album_names, mut song_names) =
            (Names::new(), Names::new(), Names::new());
        let mut rows: Vec<Row> = Vec::with_capacity(tracks.len());
        let mut by_id = HashMap::with_capacity(tracks.len());
        let mut group_of: HashMap<(u32, Vec<u32>), u32> = HashMap::new();
        let mut group_keys: Vec<(u32, Vec<u32>)> = Vec::new();
        let credit = |t: &Track| {
            if norm(clip(&t.artist)).is_empty() {
                clip(&t.album_artist).to_string()
            } else {
                clip(&t.artist).to_string()
            }
        };
        let credited: HashMap<String, Vec<String>> = tracks
            .iter()
            .map(credit)
            .collect::<HashSet<_>>()
            .into_iter()
            .map(|c| (c.clone(), credits(&c)))
            .collect();
        let known: HashSet<String> = credited.values().flatten().map(|a| artist_key(a)).collect();
        for t in tracks {
            if by_id.contains_key(&t.id) {
                continue;
            }
            by_id.insert(t.id, rows.len());
            // The album's artist only where the song names nobody: "Various Artists" is no artist.
            let credit = credit(t);
            let mut artists: Vec<u32> = Vec::new();
            for name in &credited[&credit] {
                let key = artist_key(name);
                let leader = leaders(name)
                    .into_iter()
                    .find(|k| known.contains(k))
                    .unwrap_or_else(|| key.clone());
                let n = artist_names.add(leader, name);
                artist_names.also(key, n);
                if !artists.contains(&n) {
                    artists.push(n);
                }
            }
            let artist = artists.first().copied().unwrap_or(0);
            let tagged: Vec<String> = t
                .genres
                .iter()
                .take(MAX_NAMES)
                .map(|g| clip(g).to_string())
                .collect();
            let mut genres: Vec<u32> = tagged
                .iter()
                .map(|g| (norm(g), g))
                .filter(|(k, _)| !is_no_genre(k))
                .map(|(k, g)| genre_names.add(k, g))
                .collect();
            genres.sort_unstable();
            genres.dedup();
            let title = song_key(clip(&t.title));
            let album = norm(clip(&t.album));
            let owner = clip(&t.album_artist);
            let owner = if norm(owner).is_empty() {
                credit.as_str()
            } else {
                owner
            };
            let group = *group_of.entry((artist, genres)).or_insert_with_key(|k| {
                group_keys.push(k.clone());
                group_keys.len() as u32 - 1
            });
            rows.push(Row {
                id: t.id,
                album: if album.is_empty() {
                    0
                } else {
                    album_names.add(format!("{}/{album}", artist_key(owner)), clip(&t.album))
                },
                song: if title.is_empty() {
                    0
                } else {
                    song_names.add(format!("{artist}/{title}"), "")
                },
                year: t.year,
                group,
                composers: t
                    .composers
                    .iter()
                    .take(MAX_NAMES)
                    .map(|c| clip(c))
                    .map(|c| composer_names.add(norm(c), c))
                    .filter(|&c| c != 0)
                    .collect(),
                label: label_names.add(norm(clip(&t.label)), clip(&t.label)),
                kind: t.kind,
                seasonal: is_seasonal(clip(&t.title), &tagged),
                liked: t.liked,
                rating: t.rating,
                hours_since_played: t.hours_since_played,
                artists,
            });
        }
        let artists = read_artists(&rows, &group_keys, artist_names.shown.len());
        let (rarity, weight) = read_genres(&artists, genre_names.shown.len());
        let groups = group_keys
            .into_iter()
            .map(|(artist, genres)| group(artist, genres, &artists, &rarity))
            .collect();
        let mut on_album = vec![BTreeSet::new(); album_names.shown.len()];
        let mut composer_songs = vec![0; composer_names.shown.len()];
        for r in &rows {
            on_album[r.album as usize].extend(r.artists.first());
            r.composers
                .iter()
                .for_each(|&c| composer_songs[c as usize] += 1);
        }
        on_album[0].clear();
        let album_artists = on_album
            .into_iter()
            .map(|a| {
                if (2..=MAX_ALBUM_ARTISTS).contains(&a.len()) {
                    a.into_iter().collect()
                } else {
                    Vec::new()
                }
            })
            .collect();
        Library {
            rows,
            by_id,
            groups,
            artists,
            artist_names,
            genre_names,
            composer_names,
            label_names,
            album_names,
            album_artists,
            rarity,
            weight,
            composer_songs,
        }
    }

    /// How many songs it holds.
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

fn read_artists(rows: &[Row], groups: &[(u32, Vec<u32>)], n: usize) -> Vec<Artist> {
    let mut artists: Vec<Artist> = (0..n).map(|_| Artist::default()).collect();
    let mut years: Vec<Vec<u16>> = vec![Vec::new(); n];
    let mut tagged = vec![0u32; n];
    let mut counts: Vec<BTreeMap<u32, u32>> = vec![BTreeMap::new(); n];
    for r in rows.iter().filter(|r| r.artist() != 0) {
        let a = r.artist() as usize;
        if r.year > 0 {
            years[a].push(r.year);
        }
        if r.album != 0 {
            artists[a].albums.insert(r.album);
        }
        let genres = &groups[r.group as usize].1;
        tagged[a] += u32::from(!genres.is_empty());
        genres
            .iter()
            .for_each(|&g| *counts[a].entry(g).or_default() += 1);
    }
    for (a, artist) in artists.iter_mut().enumerate() {
        years[a].sort_unstable();
        artist.year = years[a].get(years[a].len() / 2).copied().unwrap_or(0);
        artist.genres = counts[a]
            .iter()
            .map(|(&g, &c)| (g, c as f32 / tagged[a] as f32))
            .collect();
        // The genres most of its songs carry; hundreds at one artist say nothing.
        artist
            .genres
            .sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        artist.genres.truncate(MAX_NAMES);
        artist.genres.sort_unstable_by_key(|g| g.0);
    }
    artists
}

/// How rare each genre is among the artists, and its weight for [`Library::related`].
fn read_genres(artists: &[Artist], n: usize) -> (Vec<f32>, Vec<f32>) {
    let (mut held, mut weight) = (vec![0f32; n], vec![0f32; n]);
    for &(g, share) in artists.iter().flat_map(|a| &a.genres) {
        held[g as usize] += share;
        weight[g as usize] += share * share;
    }
    let known = artists.iter().filter(|a| !a.genres.is_empty()).count() as f32;
    (
        held.iter()
            .map(|h| log2(1.0 + (known + 1.0) / (h + 1.0)))
            .collect(),
        weight,
    )
}

fn group(artist: u32, genres: Vec<u32>, artists: &[Artist], rarity: &[f32]) -> Group {
    let own = match (genres.is_empty(), artist) {
        (true, _) => 0.0,
        (_, 0) => 1.0,
        _ => OWN,
    };
    let mut base: BTreeMap<u32, f32> = genres.iter().map(|&g| (g, own)).collect();
    for &(g, share) in &artists[artist as usize].genres {
        *base.entry(g).or_default() += (1.0 - own) * share;
    }
    let base: Vec<(u32, f32)> = base.into_iter().collect();
    let norm = base
        .iter()
        .map(|&(g, w)| (w * rarity[g as usize]) * (w * rarity[g as usize]))
        .sum::<f32>()
        .sqrt();
    Group { genres, base, norm }
}

impl Library {
    /// The seed's genres with those that the same artists play added: who has
    /// Punk also finds Ska, if this library's artists mix them. Weighted by
    /// rarity, length one, one number for each genre.
    pub(crate) fn related(&self, group: &Group) -> Vec<f32> {
        const RELATED: f32 = 0.4;
        /// Keeps a pair seen at one artist only from counting as much as one seen at many.
        const FEW: f32 = 2.0;
        let n = self.rarity.len();
        let mut v = vec![0f32; n];
        for &(x, w) in &group.base {
            let mut both = vec![0f32; n];
            for a in &self.artists {
                if let Ok(i) = a.genres.binary_search_by_key(&x, |g| g.0) {
                    a.genres
                        .iter()
                        .for_each(|&(y, share)| both[y as usize] += share * a.genres[i].1);
                }
            }
            for y in 0..n {
                let near =
                    both[y] / ((self.weight[x as usize] + FEW) * (self.weight[y] + FEW)).sqrt();
                v[y] = v[y].max(RELATED * w * near);
            }
        }
        for &(x, w) in &group.base {
            v[x as usize] = v[x as usize].max(w);
        }
        v.iter_mut().zip(&self.rarity).for_each(|(v, r)| *v *= r);
        let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        if norm > 0.0 {
            v.iter_mut().for_each(|x| *x /= norm);
        }
        v
    }

    /// Whom the artist shares an album with: how much that says, and on which album.
    pub(crate) fn album_mates(&self, artist: u32) -> HashMap<u32, (f32, u32)> {
        let mut mates: HashMap<u32, (f32, u32, usize)> = HashMap::new();
        for &album in &self.artists[artist as usize].albums {
            let on = &self.album_artists[album as usize];
            let says = 1.0 / log2(1.0 + on.len() as f32);
            for &a in on.iter().filter(|&&a| a != artist) {
                let m = mates.entry(a).or_insert((0.0, album, on.len()));
                m.0 += says;
                if on.len() < m.2 {
                    (m.1, m.2) = (album, on.len());
                }
            }
        }
        mates
            .into_iter()
            .map(|(a, (s, album, _))| (a, (s, album)))
            .collect()
    }

    pub(crate) fn numbers(&self, artists: &[String]) -> HashSet<u32> {
        artists
            .iter()
            .take(MAX_SIMILAR)
            .filter_map(|a| self.artist_names.find(&artist_key(clip(a))))
            .collect()
    }
}
