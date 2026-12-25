//! Song Swarm without end: when few songs are left in the queue, more are added quietly.
//!
//! What comes next is decided in `chilpa-mix` (`Endless`), on a thread; this file watches what
//! plays, tells it what was heard and what was skipped, and puts the answer at the end of the queue.
//!
//! Invariants: nothing is added unless something plays, so it never starts the music by itself; it
//! ends by itself, and says so, when another queue takes the place of its own, when Chilpa's automix
//! is switched on (two of them would pull at one queue), when nothing may come any more, and at
//! [`MOST_ROWS`] rows, because played rows cannot be taken out of Chilpa's queue; it is never stored,
//! so a new start of the program does not go on by itself; no thread is waited for.

use super::mix::NAME;
use super::start::Place;
use super::App;
use chilpa_mix::{Context, Endless, Everything, Library};
use std::collections::{HashSet, VecDeque};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

/// With so many songs left after the one that plays, more are asked for.
const FEW: usize = 10;
const EACH_TIME: usize = 15;
/// The queue is not made longer than this: about two weeks without a pause.
const MOST_ROWS: usize = 5_000;
/// A song counts as heard when so much of it was played, or when so little was left.
const HEARD: f64 = 0.8;
const LEFT_SECONDS: f64 = 10.0;
/// Files that are not there (a server away) are asked for again so many times.
const TRIES: u8 = 3;

/// A list that goes on.
pub(super) struct On {
    /// The page it was switched on from.
    page: String,
    endless: Endless,
    job: Option<Receiver<(Endless, Vec<i64>)>>,
    /// What was heard or skipped while the thread had the state.
    meanwhile: Vec<(i64, bool)>,
    /// Paths of the songs it put into the queue and their ids, the last ones.
    ids: VecDeque<(String, i64)>,
    /// The last row it knows of in the queue, and its place: gone when another queue is there.
    tail: (usize, String),
    /// What played at the last look: path, seconds, length.
    played: (String, f64, f64),
    /// Whether the number of songs left has to be looked at.
    look: bool,
    tries: u8,
}

/// Why it ends without being asked to.
#[derive(Debug, PartialEq, Eq)]
enum End {
    AutoMix,
    OtherQueue,
    Full,
}

fn end_of(automix: bool, own_queue: bool, rows: usize) -> Option<End> {
    if automix {
        Some(End::AutoMix)
    } else if !own_queue {
        Some(End::OtherQueue)
    } else {
        (rows + EACH_TIME > MOST_ROWS).then_some(End::Full)
    }
}

/// Whether a song left at second `at` of `total` was listened to or skipped. `None` when its length
/// was not known yet: that says nothing.
fn was_heard(at: f64, total: f64) -> Option<bool> {
    (total > 0.0).then_some(at >= total * HEARD || at + LEFT_SECONDS >= total)
}

impl App {
    /// The key `E` on the page: goes on without end, or no longer.
    pub(super) fn mix_on_key(&mut self) {
        let said = if self.mix_on.is_some() { self.mix_off() } else { self.mix_goes_on() };
        if let Err(why) = said {
            self.notice = why;
        }
    }

    /// Whether the open or playing Song Swarm goes on by itself.
    pub fn mix_is_on(&self) -> bool {
        self.mix_on.is_some()
    }

    pub(super) fn mix_off(&mut self) -> Result<(), String> {
        // A second "off" must not forget the one that rests.
        let Some(on) = self.mix_on.take() else {
            return Err(self.api.t("No Song Swarm goes on by itself now"));
        };
        self.mix_rests = Some(on);
        self.notice = self.api.t("Song Swarm: no more songs are added; the queue plays to its end");
        Ok(())
    }

    /// Goes on from the open page: with the queue when that is this list, and playing from the cursor when
    /// nothing plays. Another queue is left alone: nobody asked to lose it.
    pub(super) fn mix_goes_on(&mut self) -> Result<(), String> {
        let Some((seed, list)) = self.mix_list() else {
            return Err(self.api.t("Open a Song Swarm first: R on a song"));
        };
        let first = list.first().map_or(0, |(at, _, _)| *at);
        let page = self.tabs.current().key.clone();
        if self.mix_on.is_some() {
            return Err(self.api.t("Song Swarm goes on without end already; :swarm off ends that"));
        }
        // Switched off and on again: the songs it added are not in the list, but the queue is its own.
        if let Some(mut on) = self.mix_rests.take().filter(|on| on.page == page && self.now.playing && self.api.queue_paths().get(on.tail.0) == Some(&on.tail.1)) {
            (on.job, on.look, on.played) = (None, true, Default::default());
            self.mix_on = Some(on);
            self.notice = self.api.t("Song Swarm goes on without end; E on its page, or :swarm off, ends that");
            return Ok(());
        }
        // Songs that may not play are not in the queue, so it may be shorter than the list.
        let listed: HashSet<&String> = list.iter().map(|(_, path, _)| path).collect();
        if self.now.playing && !self.api.queue_paths().iter().all(|path| listed.contains(path)) {
            return Err(self.api.t("Something else plays: press Enter on a song of this list first, then E"));
        }
        if !self.now.playing {
            let cursor = self.page().cursor.max(first);
            self.play_mix_from(cursor);
        }
        let paths = self.api.queue_paths();
        // The queue is another one still when nothing of the list could be played.
        let Some(last) = paths.last().filter(|last| list.iter().any(|(_, path, _)| path == *last)) else {
            return Err(self.api.t("Nothing of this list can be played now"));
        };
        let tail = (paths.len() - 1, last.clone());
        let automix = self.api.automix_on();
        if automix {
            self.automix_off();
        }
        let ids: Vec<i64> = list.iter().map(|(_, _, id)| *id).collect();
        self.mix_on = Some(On {
            page,
            endless: Endless::new(seed, &ids),
            job: None,
            meanwhile: Vec::new(),
            ids: list.into_iter().map(|(_, path, id)| (path, id)).collect(),
            tail,
            played: Default::default(),
            look: true,
            tries: 0,
        });
        self.notice = self.api.t("Song Swarm goes on without end; E on its page, or :swarm off, ends that");
        if automix {
            self.notice = format!("{}. {}", self.notice, self.api.t("AutoMix is off now, because both order the queue"));
        }
        Ok(())
    }

    fn mix_ends(&mut self, why: String) -> bool {
        self.mix_on = None;
        self.notice = format!("{NAME}: {why}");
        true
    }

    /// Looks at what plays, on each tick. True when the window has something new to say.
    pub(super) fn mix_on_tick(&mut self) -> bool {
        let Some(on) = &mut self.mix_on else { return false };
        let paths = self.api.queue_paths();
        if let Some(end) = end_of(self.api.automix_on(), paths.get(on.tail.0) == Some(&on.tail.1), paths.len()) {
            let why = match end {
                End::AutoMix => self.api.t("AutoMix orders the queue now, so no more songs are added"),
                End::OtherQueue => self.api.t("another queue plays now, so no more songs are added"),
                End::Full => self.api.t("the queue is as long as it can be, so no more songs are added"),
            };
            return self.mix_ends(why);
        }
        if on.played.0 != self.now.path {
            let (path, at, total) = std::mem::take(&mut on.played);
            if let Some((_, id)) = on.ids.iter().find(|(known, _)| !path.is_empty() && *known == path) {
                if let Some(heard) = was_heard(at, total) {
                    if on.job.is_some() {
                        on.meanwhile.push((*id, heard));
                    }
                    if heard { on.endless.heard(*id) } else { on.endless.skipped(*id) }
                }
            }
            on.played.0.clone_from(&self.now.path);
            on.look = true;
        }
        (on.played.1, on.played.2) = (self.now.seconds, self.now.total);
        if let Some(job) = &on.job {
            match job.try_recv() {
                Ok((endless, ids)) => {
                    on.endless = endless;
                    for (id, heard) in std::mem::take(&mut on.meanwhile) {
                        if heard { on.endless.heard(id) } else { on.endless.skipped(id) }
                    }
                    on.job = None;
                    return self.mix_add(Some(ids));
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    on.job = None;
                    return self.mix_add(None);
                }
            }
            return false;
        }
        if !on.look || !self.now.playing {
            return false;
        }
        let rows = self.api.queue_order().len();
        if rows > FEW + 1 {
            on.look = false;
            return false;
        }
        match self.mix_library() {
            Ok(Some(library)) => {
                let Some(on) = &mut self.mix_on else { return false };
                let (tell, told) = channel();
                let mut endless = on.endless.clone();
                std::thread::spawn(move || {
                    let ids = next(&mut endless, &library);
                    let _ = tell.send((endless, ids));
                });
                on.job = Some(told);
                on.look = false;
                false
            }
            Ok(None) => false,
            Err(why) => self.mix_ends(why),
        }
    }

    /// Puts the songs at the end of the queue. `None` when choosing them failed.
    fn mix_add(&mut self, ids: Option<Vec<i64>>) -> bool {
        let none = ids.as_ref().is_some_and(Vec::is_empty);
        let rows: Vec<_> = self.api.track_rows(&ids.unwrap_or_default()).into_iter().flatten().filter(|row| row.available).collect();
        let Some(on) = &mut self.mix_on else { return false };
        on.tries = if rows.is_empty() { on.tries + 1 } else { 0 };
        on.look = true;
        if none || on.tries >= TRIES {
            let why = self.api.t("nothing more of the library can come, so the queue plays to its end");
            return self.mix_ends(why);
        }
        // Without something playing, adding would start the music.
        if rows.is_empty() || !self.api.now_playing().playing {
            return false;
        }
        let line = std::mem::take(&mut self.notice);
        self.add_songs(&rows, Place::End);
        // Nobody asked for these, so nothing is said about them.
        self.notice = line;
        let Some(on) = &mut self.mix_on else { return false };
        on.ids.extend(rows.into_iter().map(|row| (row.path, row.id)));
        while on.ids.len() > chilpa_mix::NO_REPEAT {
            on.ids.pop_front();
        }
        let paths = self.api.queue_paths();
        if let Some(last) = paths.last() {
            on.tail = (paths.len() - 1, last.clone());
        }
        false
    }
}

fn next(endless: &mut Endless, library: &Arc<Library>) -> Vec<i64> {
    endless.next(library, &Context::default(), EACH_TIME, &Everything).into_iter().map(|pick| pick.id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_is_heard_at_four_fifths_or_near_its_end_and_says_nothing_without_a_length() {
        assert_eq!(was_heard(159.0, 200.0), Some(false));
        assert_eq!(was_heard(160.0, 200.0), Some(true));
        assert_eq!(was_heard(20.0, 30.0), Some(true));
        assert_eq!(was_heard(19.0, 30.0), Some(false));
        assert_eq!(was_heard(0.0, 0.0), None);
    }

    #[test]
    fn it_ends_for_automix_for_another_queue_and_at_the_longest_queue() {
        assert_eq!(end_of(false, true, 30), None);
        assert_eq!(end_of(true, true, 30), Some(End::AutoMix));
        assert_eq!(end_of(false, false, 30), Some(End::OtherQueue));
        assert_eq!(end_of(false, true, MOST_ROWS - EACH_TIME), None);
        assert_eq!(end_of(false, true, MOST_ROWS), Some(End::Full));
    }
}
