//! The points. Whole numbers only, so the same input gives the same order on any machine.
use crate::key::{norm, Prepared};
use crate::{Context, Track, Why};

pub const MIN_SCORE: u32 = 25;
const SAME_ARTIST: u32 = 30;
const SIMILAR_ARTIST: u32 = 25;
const GENRE: u32 = 30;
const GENRE_EXTRA: u32 = 5;
const TOGETHER_EACH: u32 = 8;
const TOGETHER_MAX_TIMES: u32 = 3;
const SAME_ALBUM: u32 = 10;
const LIKED: u32 = 8;
const RATED_HIGH: u32 = 5;

/// What of the seed the scoring needs, worked out once.
pub struct SeedCtx<'a> {
    p: &'a Prepared,
    year: u16,
    similar: Vec<String>,
}

impl<'a> SeedCtx<'a> {
    pub fn new(p: &'a Prepared, seed: &Track, ctx: &Context) -> Self {
        SeedCtx { p, year: seed.year, similar: ctx.similar_artists.iter().map(|a| norm(a)).filter(|k| !k.is_empty()).collect() }
    }
}

fn year_points(seed: u16, cand: u16) -> Option<(u32, Why)> {
    if seed == 0 || cand == 0 {
        return None;
    }
    let d = seed.abs_diff(cand);
    match d {
        0 => Some((20, Why::SameYear(cand))),
        1..=3 => Some((15, Why::NearYear { year: cand, within: 3 })),
        4..=7 => Some((10, Why::NearYear { year: cand, within: 7 })),
        8..=12 => Some((5, Why::NearYear { year: cand, within: 12 })),
        _ => None,
    }
}

/// Points and reasons, or `None` when the song does not fit enough.
pub fn score(s: &SeedCtx, t: &Track, p: &Prepared, ctx: &Context, min: u32) -> Option<(u32, Vec<Why>)> {
    let mut pts = 0u32;
    let mut why = Vec::new();
    if p.credits.iter().any(|c| s.p.credits.contains(c)) {
        pts += SAME_ARTIST;
        why.push(Why::SameArtist);
    } else if p.credits.iter().any(|c| s.similar.contains(c)) {
        pts += SIMILAR_ARTIST;
        why.push(Why::SimilarArtist);
    }
    let shared: Vec<&(String, String)> = p.genres.iter().filter(|g| s.p.genres.iter().any(|x| x.0 == g.0)).collect();
    if let Some(first) = shared.first() {
        pts += GENRE + GENRE_EXTRA * (shared.len().min(3) as u32 - 1);
        why.push(Why::SameGenre(first.1.clone()));
    }
    if let Some(&n) = ctx.played_together.get(&t.id) {
        if n > 0 {
            pts += TOGETHER_EACH * n.min(TOGETHER_MAX_TIMES);
            why.push(Why::PlayedTogether(n));
        }
    }
    if let Some((y, w)) = year_points(s.year, t.year) {
        pts += y;
        why.push(w);
    }
    if !p.album_key.is_empty() && p.album_key == s.p.album_key {
        pts += SAME_ALBUM;
        why.push(Why::SameAlbum);
    }
    // A song that fits by nothing is never chosen, whatever the bar: it would have no reason.
    if pts < min.max(1) {
        return None;
    }
    let mut total = pts;
    if t.liked {
        total += LIKED;
        why.push(Why::Liked);
    }
    if (4..=5).contains(&t.rating) {
        total += RATED_HIGH;
        why.push(Why::Rated(t.rating));
    }
    Some((total, why))
}
