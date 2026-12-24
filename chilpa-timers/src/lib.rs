//! The sleep timer and the A-B loop as short facts for the status line.
//!
//! Invariants: the time left changes at most once a minute, so a line that
//! shows it is redrawn once a minute and is quiet in between; a timer that has
//! run out is `Left::Ended`, never "0 min"; a clock never wraps.

/// What is left of a sleep timer, in the unit the line shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Left {
    /// Nothing left: it is about to stop.
    Seconds,
    /// A whole number of minutes, rounded up: 1 to 59.
    Minutes(u64),
    /// Hours and the minutes beyond them (minutes 0 to 59).
    Hours(u64, u64),
}

/// The time left, from whole seconds. Rounded up to the minute, so 61 s is 2 min.
pub fn left(seconds: u64) -> Left {
    if seconds == 0 {
        return Left::Seconds;
    }
    let minutes = seconds.div_ceil(60);
    if minutes < 60 { Left::Minutes(minutes) } else { Left::Hours(minutes / 60, minutes % 60) }
}

/// A position as `m:ss`, or `h:mm:ss` from an hour on.
pub fn clock(seconds: f64) -> String {
    let whole = if seconds.is_finite() && seconds > 0.0 { seconds as u64 } else { 0 };
    let (h, m, s) = (whole / 3600, whole % 3600 / 60, whole % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

/// The loop as the facade reports it (`ab_state`): none, a start waiting for
/// its end, or both marks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Marks {
    None,
    Start(f64),
    Loop(f64, f64),
}

impl Marks {
    pub fn from_state(state: (i32, f64, f64)) -> Marks {
        match state {
            (1, a, _) => Marks::Start(a),
            (2, a, b) => Marks::Loop(a, b),
            _ => Marks::None,
        }
    }

    /// Whole seconds of both marks, which is all that is drawn.
    pub fn whole(self) -> (i32, u64, u64) {
        let s = |x: f64| if x.is_finite() && x > 0.0 { x as u64 } else { 0 };
        match self {
            Marks::None => (0, 0, 0),
            Marks::Start(a) => (1, s(a), 0),
            Marks::Loop(a, b) => (2, s(a), s(b)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn rounds_up_to_the_minute() {
        assert_eq!(left(0), Left::Seconds);
        assert_eq!(left(1), Left::Minutes(1));
        assert_eq!(left(59), Left::Minutes(1));
        assert_eq!(left(60), Left::Minutes(1));
        assert_eq!(left(61), Left::Minutes(2));
        assert_eq!(left(3540), Left::Minutes(59));
        assert_eq!(left(3541), Left::Hours(1, 0));
        assert_eq!(left(5400), Left::Hours(1, 30));
    }

    #[test]
    fn clocks() {
        assert_eq!(clock(65.9), "1:05");
        assert_eq!(clock(3725.0), "1:02:05");
        assert_eq!(clock(f64::NAN), "0:00");
        assert_eq!(clock(-4.0), "0:00");
    }

    #[test]
    fn marks_from_the_facade() {
        assert_eq!(Marks::from_state((0, 1.0, 2.0)), Marks::None);
        assert_eq!(Marks::from_state((1, 65.4, 0.0)).whole(), (1, 65, 0));
        assert_eq!(Marks::from_state((2, 5.0, 70.9)).whole(), (2, 5, 70));
    }

    proptest! {
        #[test]
        fn quiet_within_a_minute(s in 61u64..86_400) {
            // Two seconds inside the same minute give the same words.
            let base = s.div_ceil(60) * 60;
            prop_assert_eq!(left(base), left(base - 59));
        }

        #[test]
        fn never_wraps(s in any::<u64>()) {
            let _ = left(s / 2);
        }

        #[test]
        fn clock_has_two_digit_seconds(x in any::<f64>()) {
            let c = clock(x);
            let s = c.rsplit(':').next().unwrap();
            prop_assert_eq!(s.len(), 2);
        }
    }
}
