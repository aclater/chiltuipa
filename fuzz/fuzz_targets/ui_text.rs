//! Text from tags, names, plugins and servers, as it is cut to its columns and
//! drawn: no control character in a cell, and the width the characters add up to.
//! (Bidirectional controls and grapheme widths are known faults, kept in the
//! ignored property tests; they are not asserted here.)
#![no_main]

use chiltuipa::ui::fit;
use libfuzzer_sys::fuzz_target;
use ratatui::{buffer::Buffer, layout::Rect, text::Line, widgets::Widget};
use unicode_width::UnicodeWidthChar;

fuzz_target!(|data: &[u8]| {
    let Some((&width, rest)) = data.split_first() else { return };
    let width = usize::from(width);
    let text = String::from_utf8_lossy(rest);
    let out = fit(&text, width);
    assert!(!out.chars().any(char::is_control), "{out:?}");
    assert_eq!(out.chars().map(|c| c.width().unwrap_or(0)).sum::<usize>(), width, "{text:?}");
    let area = Rect::new(0, 0, (width.max(1)) as u16, 1);
    let mut buffer = Buffer::empty(area);
    Line::raw(out).render(area, &mut buffer);
    for cell in buffer.content() {
        assert!(!cell.symbol().chars().any(char::is_control));
    }
});
