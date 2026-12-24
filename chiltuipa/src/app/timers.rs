//! The sleep timer and the A-B loop in words: what is shown beside the
//! transport, and the notices when either is set, cleared or ends.
//!
//! Invariants: the words are made from whole minutes (rounded up) and whole
//! seconds of the marks, so `timers_tick` says "changed" at most once a
//! minute for the timer and only when a mark moves for the loop; nothing here
//! asks for a redraw while both are idle. The timer itself runs in the
//! facade's `poll`; this only reads it.

use super::App;
use chilpa_timers::{clock, left, Left, Marks};

/// What was last put into words, to tell when it changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Timers {
    sleep: String,
    ab: String,
}

impl App {
    /// The facts for the transport line: "sleep 12 min left", "loop 1:05 to 2:10".
    pub fn timers_text(&self) -> Vec<String> {
        [&self.timers.sleep, &self.timers.ab].into_iter().filter(|s| !s.is_empty()).cloned().collect()
    }

    /// Reads the timer and the loop. True when their words changed, or when
    /// the timer ran out (which is said in the notice line).
    pub(super) fn timers_tick(&mut self) -> bool {
        let remaining = self.api.sleep_timer_remaining().map(|d| d.as_secs());
        let sleep = remaining.map(|s| self.sleep_words(s)).unwrap_or_default();
        let marks = Marks::from_state(self.api.ab_state());
        let ab = self.loop_words(marks);
        // Gone without the listener asking (it ran out, or playback ended and the facade let it go).
        let ended = remaining.is_none() && !self.timers.sleep.is_empty();
        let changed = sleep != self.timers.sleep || ab != self.timers.ab;
        self.timers.sleep = sleep;
        self.timers.ab = ab;
        if ended {
            self.notice = self.api.t("Sleep timer ended");
        }
        changed
    }

    fn sleep_words(&self, seconds: u64) -> String {
        let (api, shown) = (&self.api, |n: u64| n.to_string());
        match left(seconds) {
            Left::Seconds => api.t("sleep ending"),
            Left::Minutes(m) => api.tf("sleep {} min left", "sleep {} min left", m as i64, &[&shown(m)]),
            Left::Hours(h, m) => api.tf("sleep {} h {} min left", "sleep {} h {} min left", h as i64, &[&shown(h), &shown(m)]),
        }
    }

    fn loop_words(&self, marks: Marks) -> String {
        match marks.whole() {
            (1, a, _) => self.api.tf("loop from {}, waiting for its end", "loop from {}, waiting for its end", 1, &[&clock(a as f64)]),
            (2, a, b) => self.api.tf("loop {} to {}", "loop {} to {}", 1, &[&clock(a as f64), &clock(b as f64)]),
            _ => String::new(),
        }
    }

    /// `:sleep N`, `:sleep off`. A timer is the facade's; an unusable number was
    /// already refused by the command line.
    pub(super) fn sleep_action(&mut self, argument: Option<&str>) {
        match argument.map(str::trim) {
            Some("off") | None => {
                self.api.set_sleep_timer(None);
                self.timers_tick();
                self.notice = self.api.t("Sleep timer off");
            }
            Some(minutes) => {
                self.api.sleep_in_minutes(minutes.parse().unwrap_or(0));
                self.timers_tick();
                self.notice = self.timers.sleep.clone();
            }
        }
    }

    /// The A-B loop key or `:loop a|b|off`. The facade's command line has
    /// already marked for the command; a key marks the next step here:
    /// start, end, then clear.
    pub(super) fn loop_action(&mut self, argument: Option<&str>) {
        if argument.is_none() {
            match self.api.ab_state().0 {
                2 => self.api.ab_clear(),
                _ => self.api.ab_mark(),
            }
        }
        self.timers_tick();
        self.notice = match Marks::from_state(self.api.ab_state()) {
            Marks::None => self.api.t("Loop off"),
            marks => self.loop_words(marks),
        };
    }
}

#[cfg(test)]
mod tests {
    use chilpa_timers::{left, Left};

    #[test]
    fn the_last_minute_is_one_phrase() {
        assert_eq!(left(1), left(60));
        assert_eq!(left(0), Left::Seconds);
    }
}
