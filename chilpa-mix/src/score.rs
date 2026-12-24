//! The points. Measured on a real library, see `docs/more-like-this.md`.
use crate::index::{log2, Library, Row};
use crate::{Context, Why};
use std::collections::{HashMap, HashSet};

/// The least points of fit a song needs to be in a list.
pub const MIN_SCORE: u32 = 150;
const GENRE: f32 = 1000.0;
/// Genres less near than this disagree.
const NEAR: f32 = 0.1;
const YEAR: f32 = 300.0;
/// At this many years apart a year is worth half.
const YEARS: f32 = 8.0;
/// Further apart than this the year is no reason to name.
const YEARS_NAMED: u16 = 10;
const SAME_ARTIST: f32 = 300.0;
const SIMILAR_ARTIST: f32 = 500.0;
const SHARED_ALBUM: f32 = 500.0;
/// So much shared album says everything there is to say.
const SHARED_ALBUM_FULL: f32 = 1.0;
const COMPOSER: f32 = 150.0;
const LABEL: f32 = 100.0;
const TOGETHER_EACH: f32 = 120.0;
const TOGETHER_MAX_TIMES: u32 = 3;
/// For an artist of whom the listener has many albums.
const MANY_ALBUMS: f32 = 200.0;
const ALBUMS_FULL: f32 = 3.46;
const LIKED: f32 = 100.0;
const RATED_HIGH: f32 = 60.0;
/// More reasons than this are not read.
const MAX_WHY: usize = 2;

/// What of the seed the scoring needs, worked out once.
pub struct Seed<'a> {
    lib: &'a Library,
    ctx: &'a Context,
    row: &'a Row,
    year: u16,
    genres: Vec<f32>,
    /// For each group of the library how near its genres are, 0 to 1.
    near: Vec<f32>,
    mates: HashMap<u32, (f32, u32)>,
    similar: HashSet<u32>,
}

/// The parts of a score that are worth naming, with their points.
type Parts = Vec<(f32, Why)>;

impl<'a> Seed<'a> {
    pub fn new(lib: &'a Library, row: &'a Row, ctx: &'a Context) -> Self {
        let genres = lib.related(&lib.groups[row.group as usize]);
        let near = lib
            .groups
            .iter()
            .map(|g| {
                let dot: f32 = g
                    .base
                    .iter()
                    .map(|&(x, w)| w * lib.rarity[x as usize] * genres[x as usize])
                    .sum();
                if g.norm > 0.0 {
                    dot / g.norm
                } else {
                    0.0
                }
            })
            .collect();
        let artist = row.artist();
        let mates = if artist == 0 {
            HashMap::new()
        } else {
            lib.album_mates(artist)
        };
        Seed {
            lib,
            ctx,
            row,
            year: year(lib, row),
            genres,
            near,
            mates,
            similar: lib.numbers(&ctx.similar_artists),
        }
    }

    /// Points of fit without likes, ratings and albums, or `None` under the bar;
    /// then the points in all, and whether the year is all there is although
    /// the seed's genres are known.
    pub fn score(&self, r: &Row, min: u32) -> Option<(u32, bool)> {
        let mut fit = 0.0;
        let mut only_year = true;
        self.parts(r, &mut |points, part| {
            fit += points;
            only_year &= matches!(part, Part::Year(_))
                || (matches!(part, Part::Genre) && points < GENRE * NEAR);
        });
        // A song that fits by nothing is never chosen, whatever the bar: it would have no reason.
        if fit < min.max(1) as f32 {
            return None;
        }
        let albums = self.lib.artists[r.artist() as usize].albums.len();
        fit += MANY_ALBUMS * (log2(1.0 + albums as f32) / ALBUMS_FULL).min(1.0);
        if r.liked {
            fit += LIKED;
        }
        if (4..=5).contains(&r.rating) {
            fit += RATED_HIGH;
        }
        Some((
            fit as u32,
            only_year && self.genres.iter().any(|&g| g > 0.0),
        ))
    }

    /// The reasons of a song that was chosen, the strongest first.
    pub fn why(&self, r: &Row) -> Vec<Why> {
        let mut parts: Parts = Vec::new();
        self.parts(r, &mut |points, part| {
            parts.extend(self.name(r, part).map(|w| (points, w)))
        });
        parts.sort_by(|a, b| b.0.total_cmp(&a.0));
        // A year is worth naming beside anything, but far apart it is no reason unless it is the only one.
        let far = |w: &Why| matches!(w, Why::NearYear { apart, .. } if *apart > YEARS_NAMED);
        if parts.iter().any(|p| !far(&p.1)) {
            parts.retain(|p| !far(&p.1));
        }
        let mut why: Vec<Why> = parts.into_iter().map(|p| p.1).take(MAX_WHY).collect();
        if r.liked {
            why.push(Why::Liked);
        }
        if (4..=5).contains(&r.rating) {
            why.push(Why::Rated(r.rating));
        }
        why
    }

    fn parts(&self, r: &Row, add: &mut dyn FnMut(f32, Part)) {
        let artist = r.artist();
        if r.artists.iter().any(|a| self.row.artists.contains(a)) {
            add(SAME_ARTIST, Part::Artist);
        } else {
            if r.artists.iter().any(|a| self.similar.contains(a)) {
                add(SIMILAR_ARTIST, Part::Similar);
            }
            if let Some(&(says, album)) = self.mates.get(&artist) {
                add(
                    SHARED_ALBUM * (says / SHARED_ALBUM_FULL).min(1.0),
                    Part::Album(album),
                );
            }
            let common = (self.lib.rows.len() / 50).max(20) as u32;
            let same = |c: &&u32| {
                self.row.composers.contains(c) && self.lib.composer_songs[**c as usize] <= common
            };
            if let Some(&c) = r.composers.iter().find(same) {
                add(COMPOSER, Part::Composer(c));
            }
        }
        let near = self.near[r.group as usize];
        if near > 0.0 {
            add(GENRE * near, Part::Genre);
        }
        if let Some(&n) = self.ctx.played_together.get(&r.id).filter(|&&n| n > 0) {
            add(
                TOGETHER_EACH * n.min(TOGETHER_MAX_TIMES) as f32,
                Part::Together(n),
            );
        }
        let y = year(self.lib, r);
        // The year alone brings songs together only where a genre is not known, not where the genres disagree.
        let known =
            self.genres.iter().any(|&g| g > 0.0) && self.lib.groups[r.group as usize].norm > 0.0;
        if y > 0 && self.year > 0 && (near >= NEAR || !known) {
            let d = y.abs_diff(self.year) as f32 / YEARS;
            add(YEAR / (1.0 + d * d), Part::Year(y));
        }
        if r.label != 0 && r.label == self.row.label {
            add(LABEL, Part::Label(r.label));
        }
    }

    fn name(&self, r: &Row, part: Part) -> Option<Why> {
        let lib = self.lib;
        Some(match part {
            Part::Artist => Why::SameArtist,
            Part::Similar => Why::SimilarArtist,
            Part::Album(a) => Why::SharedAlbum(lib.album_names.shown[a as usize].clone()),
            Part::Composer(c) => Why::SameComposer(lib.composer_names.shown[c as usize].clone()),
            Part::Label(l) => Why::SameLabel(lib.label_names.shown[l as usize].clone()),
            Part::Together(n) => Why::PlayedTogether(n),
            Part::Year(y) if r.year == 0 => Why::ArtistYear(y),
            Part::Year(y) if self.row.year > 0 && y == self.year => Why::SameYear(y),
            Part::Year(y) => Why::NearYear {
                year: y,
                apart: y.abs_diff(self.year),
            },
            Part::Genre => return self.genre(r),
        })
    }

    /// The genre that says most: one of the song that the seed or its artist has, else one of the song's
    /// own that is near, else one its artist plays.
    fn genre(&self, r: &Row) -> Option<Why> {
        let g = &self.lib.groups[r.group as usize];
        let own = &self.lib.groups[self.row.group as usize].base;
        let points = |x: u32| self.genres[x as usize] * self.lib.rarity[x as usize];
        let best = |it: &mut dyn Iterator<Item = (u32, f32)>| {
            it.filter(|p| p.1 > 0.0)
                .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))
                .map(|p| p.0)
        };
        let shown = |x: u32| self.lib.genre_names.shown[x as usize].clone();
        if let Some(x) = best(
            &mut g
                .genres
                .iter()
                .filter(|x| own.iter().any(|o| o.0 == **x))
                .map(|&x| (x, points(x))),
        ) {
            return Some(Why::SameGenre(shown(x)));
        }
        if let Some(x) = best(&mut g.genres.iter().map(|&x| (x, points(x)))) {
            return Some(Why::NearGenre(shown(x)));
        }
        best(&mut g.base.iter().map(|&(x, w)| (x, w * points(x))))
            .map(|x| Why::ArtistGenre(shown(x)))
    }
}

/// One part of a score, before it is put into words.
#[derive(Clone, Copy)]
pub enum Part {
    Artist,
    Similar,
    Album(u32),
    Composer(u32),
    Genre,
    Together(u32),
    Year(u16),
    Label(u32),
}

/// The song's year, else the middle one of its artist's songs.
fn year(lib: &Library, r: &Row) -> u16 {
    if r.year > 0 {
        r.year
    } else {
        lib.artists[r.artist() as usize].year
    }
}
