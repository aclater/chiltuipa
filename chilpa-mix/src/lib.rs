//! A playlist from one song.
//!
//! Give it the songs of a library with what is known of each, and one song to
//! start from (the seed). It returns the songs that fit the seed best, the seed
//! first, each with the reason it is in the list in plain words. The score
//! comes from tags (artist, album, genre, year) and from the listener's own
//! history (what was played together, likes, ratings, what was played a short
//! while ago). The rules are written in `docs/more-like-this.md`.
//!
//! No terminal code, no I/O, no clock, no network, no database, no Chilpa
//! crate, and no music server is asked: songs that live on a server take part
//! with their tags and history like all others. The same input gives the same
//! list. Randomness exists only when the caller passes a nonzero
//! [`Options::variation`], and then it is a fixed function of that number.

mod key;
mod score;
mod why;

pub use why::Why;

use std::collections::{BTreeMap, HashMap, HashSet};

/// The most songs one list can hold, whatever `len` asks for.
pub const MAX_LEN: usize = 1000;

/// What a track is, for the rule that keeps talk and silence out of a mix.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Music,
    /// A spoken track (a podcast, an audiobook, an announcement).
    Spoken,
    /// A silent track (a hidden-track gap, a pause).
    Silent,
}

/// What the mix reads of one track. Ids must be unique; the first row with an
/// id is the one used. Text is tag text as the files wrote it: the caller
/// must clean it before drawing, this crate does not.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Track {
    pub id: i64,
    pub title: String,
    pub artist: String,
    pub album_artist: String,
    pub album: String,
    pub genres: Vec<String>,
    /// Zero when the file does not say.
    pub year: u16,
    pub kind: Kind,
    /// The listener liked it.
    pub liked: bool,
    /// 0 for none, otherwise 1 to 5.
    pub rating: u8,
    /// Hours since it was last played; `None` when never.
    pub hours_since_played: Option<u32>,
}

/// What the caller knows about the seed beyond tags.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Context {
    /// Track id to how many times it was played in the same session as the
    /// seed (from the play history).
    pub played_together: BTreeMap<i64, u32>,
    /// Artists the seed's artist is said to be similar to (from a plug-in the
    /// listener switched on). Empty when there is none.
    pub similar_artists: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// How many songs, the seed included when it is. Cut to [`MAX_LEN`].
    pub len: usize,
    /// Zero: ties are broken by track id. Nonzero: by a fixed mixing of this
    /// number and the id, so "again" gives another, equally good order.
    pub variation: u64,
    /// The seed is the first song of the list.
    pub include_seed: bool,
    /// At most this many songs of one artist, the seed's included. 0 is no cap.
    pub max_per_artist: usize,
    /// At most this many songs of one album, the seed's included. 0 is no cap.
    pub max_per_album: usize,
    /// Songs played less than this many hours ago stay out. 0 keeps all.
    pub min_hours_since_played: u32,
    /// A song needs at least this many points of fit (before likes and ratings); never less than 1.
    pub min_score: u32,
    /// Songs to leave out, for example those of the list the listener just saw.
    pub skip: Vec<i64>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            len: 25,
            variation: 0,
            include_seed: true,
            max_per_artist: 2,
            max_per_album: 1,
            min_hours_since_played: 6,
            min_score: score::MIN_SCORE,
            skip: Vec::new(),
        }
    }
}

/// One song of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    pub id: i64,
    /// Points of fit; `u32::MAX` for the seed.
    pub score: u32,
    /// Why, as data, never empty. The terminal part words it in the
    /// listener's language from this.
    pub why: Vec<Why>,
    /// Why, in plain English, never empty ("Same genre (Jazz), same year (1977)").
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mix {
    /// Best first; the seed first when included.
    pub picks: Vec<Pick>,
    /// How many songs were scored (the library without the seed and the
    /// duplicate ids).
    pub considered: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MixError {
    /// The seed id is not among the tracks (an empty library included).
    SeedNotFound(i64),
}

impl std::fmt::Display for MixError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MixError::SeedNotFound(id) => write!(f, "the song {id} is not in the library"),
        }
    }
}

impl std::error::Error for MixError {}

fn mixing(variation: u64, id: i64) -> u64 {
    if variation == 0 {
        return 0;
    }
    // splitmix64: a fixed, well-spread function of both numbers.
    let mut z = variation ^ (id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// The songs that fit `seed` best, see the crate docs and `docs/more-like-this.md`.
pub fn mix(seed: i64, tracks: &[Track], ctx: &Context, opts: &Options) -> Result<Mix, MixError> {
    let mut seen = HashSet::new();
    let rows: Vec<&Track> = tracks.iter().filter(|t| seen.insert(t.id)).collect();
    let seed_track = *rows.iter().find(|t| t.id == seed).ok_or(MixError::SeedNotFound(seed))?;
    let len = opts.len.min(MAX_LEN);
    let sp = key::Prepared::new(seed_track);
    let seed_ctx = score::SeedCtx::new(&sp, seed_track, ctx);
    let skip: HashSet<i64> = opts.skip.iter().copied().collect();

    let mut scored: Vec<(u32, u64, i64, key::Prepared, Vec<Why>)> = Vec::new();
    let mut considered = 0;
    for t in rows.iter().filter(|t| t.id != seed) {
        considered += 1;
        if t.kind != Kind::Music || skip.contains(&t.id) {
            continue;
        }
        if let Some(h) = t.hours_since_played {
            if h < opts.min_hours_since_played {
                continue;
            }
        }
        let p = key::Prepared::new(t);
        let Some((points, why)) = score::score(&seed_ctx, t, &p, ctx, opts.min_score) else { continue };
        scored.push((points, mixing(opts.variation, t.id), t.id, p, why));
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));

    let mut picks = Vec::new();
    let mut artists: HashMap<String, usize> = HashMap::new();
    let mut albums: HashMap<String, usize> = HashMap::new();
    let mut recordings: HashSet<String> = HashSet::new();
    *artists.entry(sp.artist.clone()).or_default() += 1;
    *albums.entry(sp.album_key.clone()).or_default() += 1;
    recordings.insert(sp.recording.clone());
    if opts.include_seed && len > 0 {
        picks.push(pick(seed, u32::MAX, vec![Why::Seed]));
    }
    for (points, _, id, p, why) in scored {
        if picks.len() >= len {
            break;
        }
        if !p.recording.is_empty() && recordings.contains(&p.recording) {
            continue;
        }
        if opts.max_per_artist > 0 && !p.artist.is_empty() && artists.get(&p.artist).copied().unwrap_or(0) >= opts.max_per_artist {
            continue;
        }
        if opts.max_per_album > 0 && !p.album_key.is_empty() && albums.get(&p.album_key).copied().unwrap_or(0) >= opts.max_per_album {
            continue;
        }
        if !p.recording.is_empty() {
            recordings.insert(p.recording.clone());
        }
        if !p.artist.is_empty() {
            *artists.entry(p.artist.clone()).or_default() += 1;
        }
        if !p.album_key.is_empty() {
            *albums.entry(p.album_key.clone()).or_default() += 1;
        }
        picks.push(pick(id, points, why));
    }
    Ok(Mix { picks, considered })
}

fn pick(id: i64, score: u32, why: Vec<Why>) -> Pick {
    let reason = why::sentence(&why);
    Pick { id, score, why, reason }
}
