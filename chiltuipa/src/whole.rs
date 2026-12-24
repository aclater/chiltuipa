//! One write for one frame.
//!
//! Standard output hands on what it gets in pieces of about a thousand bytes, and the terminal library
//! flushes several times in one frame. A terminal that reads between two pieces shows half a frame, and
//! tells a screen reader half a word: "Pla", then "ying: Dew" (#103). Here a frame is collected and
//! written at once.
//!
//! Invariants: nothing reaches the terminal before `send`; what is written beside this (the alternate
//! screen, the mouse) is written between two frames, never inside one.

use std::cell::RefCell;
use std::io::{self, Write};
use std::rc::Rc;

/// The writer the frames are drawn to. A clone writes to the same frame.
#[derive(Clone, Default)]
pub struct Whole(Rc<RefCell<Vec<u8>>>);

impl Whole {
    /// Writes what was collected to `out` in one go.
    pub fn send(&self, out: &mut impl Write) -> io::Result<()> {
        let frame = std::mem::take(&mut *self.0.borrow_mut());
        if frame.is_empty() {
            return Ok(());
        }
        out.write_all(&frame)?;
        out.flush()
    }
}

impl Write for Whole {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    /// The end of a frame is `send`, not a flush.
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Standard output without its buffer of lines, which would cut a frame into pieces again.
pub fn terminal() -> io::Result<impl Write> {
    #[cfg(unix)]
    {
        use std::os::fd::AsFd;
        Ok(std::fs::File::from(io::stdout().as_fd().try_clone_to_owned()?))
    }
    #[cfg(not(unix))]
    Ok(io::stdout())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Counts the writes it gets.
    #[derive(Default)]
    struct Counted(Vec<Vec<u8>>);

    impl Write for Counted {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.push(bytes.to_vec());
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_frame_drawn_by_the_terminal_library_is_one_write() {
        let whole = Whole::default();
        let backend = ratatui::backend::CrosstermBackend::new(whole.clone());
        let options = ratatui::TerminalOptions { viewport: ratatui::Viewport::Fixed(ratatui::layout::Rect::new(0, 0, 100, 30)) };
        let mut screen = ratatui::Terminal::with_options(backend, options).unwrap();
        let mut out = Counted::default();
        for text in ["Playing: Dew ".repeat(200), "Paused: Dew ".repeat(200)] {
            screen.draw(|frame| {
                frame.render_widget(ratatui::widgets::Paragraph::new(text.clone()).wrap(Default::default()), frame.area());
                frame.set_cursor_position((3, 4));
            }).unwrap();
            whole.send(&mut out).unwrap();
        }
        whole.send(&mut out).unwrap();
        assert_eq!(out.0.len(), 2, "one for each frame, none for nothing");
        assert!(out.0[0].len() > 2000);
    }
}
