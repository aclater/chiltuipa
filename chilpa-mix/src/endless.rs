//! A list that goes on: a few songs at a time, from the song it started with and from what was
//! listened to since.
//!
//! Invariants: no song (and no other edition of it) twice within the last [`NO_REPEAT`] chosen, no
//! artist twice within [`ARTIST_GAP`], as long as the library has enough of both; what is kept is
//! bounded whatever the number of steps; the same calls give the same songs.

use crate::index::{Library, Row};
use crate::score::{Seed, MIN_SCORE};
use crate::{mixing, pick, Allow, Context, Kind, Pick, Why, VARIATION};
use std::collections::{HashSet, VecDeque};

/// A song does not come again among this many. In a small library: among three quarters of its songs.
pub const NO_REPEAT: usize = 500;
/// Among this many songs in a row an artist comes once.
pub const ARTIST_GAP: usize = 10;
/// The songs heard to the end that lead on. Few, so that it drifts and does not wander off.
const LEADS: usize = 4;
/// The skipped songs whose like is held back.
const SKIPS: usize = 16;
/// So many of the best are looked at again for what was skipped.
const LOOKED_AT: usize = 400;

/// Where a list that goes on stands. Give it a [`Library`] each time, which may have changed since.
#[derive(Clone, Debug)]
pub struct Endless {
    seed: i64,
    /// The last songs chosen, the newest at the end.
    chosen: VecDeque<i64>,
    heard: VecDeque<i64>,
    skipped: VecDeque<i64>,
    step: u64,
}

fn keep(list: &mut VecDeque<i64>, id: i64, most: usize) {
    list.retain(|&other| other != id);
    list.push_back(id);
    while list.len() > most {
        list.pop_front();
    }
}

impl Endless {
    /// Goes on from `seed`, after the songs that are in the queue already, in their order.
    pub fn new(seed: i64, queued: &[i64]) -> Self {
        let mut chosen = VecDeque::new();
        for &id in queued {
            keep(&mut chosen, id, NO_REPEAT);
        }
        Endless {
            seed,
            chosen,
            heard: VecDeque::new(),
            skipped: VecDeque::new(),
            step: 0,
        }
    }

    /// The song was listened to: the next ones may be like it.
    pub fn heard(&mut self, id: i64) {
        self.skipped.retain(|&other| other != id);
        keep(&mut self.heard, id, LEADS);
    }

    /// The song was skipped: what is like it is held back.
    pub fn skipped(&mut self, id: i64) {
        self.heard.retain(|&other| other != id);
        keep(&mut self.skipped, id, SKIPS);
    }

    /// The next songs, `wanted` of them or fewer. None at all means that nothing may be chosen.
    pub fn next(&mut self, lib: &Library, ctx: &Context, wanted: usize, allow: &dyn Allow) -> Vec<Pick> {
        self.step += 1;
        let row = |id: &i64| lib.by_id.get(id).map(|&i| &lib.rows[i]);
        let start = row(&self.seed);
        let seasonal = start.is_some_and(|r| r.seasonal);
        let may: Vec<&Row> = lib
            .rows
            .iter()
            .filter(|r| r.kind == Kind::Music && r.seasonal == seasonal && lib.allowed(r, allow))
            .collect();
        let window = NO_REPEAT.min(may.len() * 3 / 4);

        // It leads from the first song and from what was heard since, in turns; the others help
        // when that one has nothing left.
        let mut leads: Vec<&Row> = start.into_iter().collect();
        leads.extend(self.heard.iter().rev().filter_map(row));
        // Every other time one of those heard, the newest first, each in its turn.
        let others = leads.len().saturating_sub(1);
        if self.step.is_multiple_of(2) && others > 0 {
            leads.swap(0, 1 + (self.step / 2 - 1) as usize % others);
        }
        let skips: Vec<Seed> = self.skipped.iter().filter_map(row).map(|r| Seed::new(lib, r, ctx)).collect();

        let mut picks: Vec<Pick> = Vec::new();
        for lead in &leads {
            if picks.len() >= wanted {
                break;
            }
            let scoring = Seed::new(lib, lead, ctx);
            let shuffle = mixing(self.step, lead.id);
            let mut fit: Vec<(u32, u64, &Row)> = may
                .iter()
                .filter(|r| r.id != lead.id)
                .filter_map(|r| {
                    let (points, weak) = scoring.score(r, MIN_SCORE)?;
                    let chance = mixing(shuffle, r.id);
                    // What only shares the year is no fit here: it would lead away at once.
                    (!weak).then_some((points + (chance % (VARIATION + 1)) as u32, chance, *r))
                })
                .collect();
            let best = |a: &(u32, u64, &Row), b: &(u32, u64, &Row)| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.id.cmp(&b.2.id));
            fit.sort_unstable_by(best);
            if !skips.is_empty() {
                let look = fit.len().min(LOOKED_AT);
                for (points, _, r) in &mut fit[..look] {
                    let like = skips.iter().filter_map(|s| s.score(r, MIN_SCORE)).map(|s| s.0).max().unwrap_or(0);
                    *points = points.saturating_sub(like / 2);
                }
                fit[..look].sort_unstable_by(best);
            }
            self.take(lib, window, ARTIST_GAP, wanted, fit.iter().map(|f| f.2), |r| scoring.why(r), &mut picks);
        }
        if picks.len() < wanted {
            // Nothing near is left. Better a song from further away than silence, and an artist
            // again before that only where the library has too few.
            let shuffle = mixing(self.step, self.seed);
            let mut far = may;
            far.sort_unstable_by_key(|r| (mixing(shuffle, r.id), r.id));
            for gap in [ARTIST_GAP, ARTIST_GAP / 2, 2, 1] {
                self.take(lib, window, gap, wanted, far.iter().copied(), |_| vec![Why::FurtherAway], &mut picks);
            }
        }
        picks
    }

    /// Takes from `from`, in order, what the rules allow, until there are `wanted`.
    #[allow(clippy::too_many_arguments)]
    fn take<'a>(
        &mut self,
        lib: &Library,
        window: usize,
        gap: usize,
        wanted: usize,
        from: impl Iterator<Item = &'a Row>,
        why: impl Fn(&Row) -> Vec<Why>,
        picks: &mut Vec<Pick>,
    ) {
        let mut left: Vec<&Row> = from.collect();
        while picks.len() < wanted {
            let last = |n: usize| self.chosen.iter().rev().take(n).filter_map(|id| lib.by_id.get(id)).map(|&i| &lib.rows[i]);
            let ids: HashSet<i64> = self.chosen.iter().rev().take(window).copied().collect();
            let songs: HashSet<u32> = last(window).map(|r| r.song).filter(|&s| s != 0).collect();
            let artists: HashSet<u32> = last(gap - 1).flat_map(|r| r.artists.iter().copied()).collect();
            // A song that came already is out for the rest of this call, an artist only for now.
            left.retain(|r| !ids.contains(&r.id) && !songs.contains(&r.song));
            let Some(at) = left.iter().position(|r| !r.artists.iter().any(|a| artists.contains(a))) else { return };
            let r = left.remove(at);
            keep(&mut self.chosen, r.id, NO_REPEAT);
            picks.push(pick(r.id, 0, why(r)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_kept_stays_bounded() {
        let mut on = Endless::new(1, &(0..2_000).collect::<Vec<_>>());
        for id in 0..5_000 {
            if id % 3 == 0 { on.skipped(id) } else { on.heard(id) }
        }
        assert_eq!((on.chosen.len(), on.heard.len(), on.skipped.len()), (NO_REPEAT, LEADS, SKIPS));
    }
}
