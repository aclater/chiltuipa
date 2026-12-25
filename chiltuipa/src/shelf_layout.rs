//! Shelves: the page stays one flat list of rows, and this lays it out.
//!
//! The rows of the page are headings and tiles in one list, so the cursor is
//! one number as in the plain list and everything built on it (open, the
//! mouse, the screen reader) keeps its meaning. A shelf is a heading and the
//! tiles after it. This module cuts the list into shelves, moves the cursor
//! from tile to tile, picks the size of the covers, and says where each tile
//! goes inside an area given in cells. Pure data: no drawing, no I/O.

/// What a row of the page is, as far as layout goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    Heading,
    Tile,
}

/// Text lines under a cover: title, artist, reason (blank when there is none).
pub const TEXT_LINES: u16 = 3;

/// Cover size in cells. The tile is the cover with one blank column on its
/// right (the gap, where the text of the neighbour must not reach) and three
/// lines below it (title, artist, reason).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tile {
    pub cover_cols: u16,
    pub cover_rows: u16,
}

impl Tile {
    pub fn width(&self) -> u16 {
        self.cover_cols.saturating_add(1)
    }

    pub fn height(&self) -> u16 {
        self.cover_rows.saturating_add(TEXT_LINES)
    }
}

/// Cover rows tried, largest first, with how many shelves must be seen at
/// once for that size. A shelf takes its heading, a blank line, the tile and
/// a blank line before the next heading; only whole shelves are shown. Three
/// shelves are preferred to bigger covers: a 120x40 window shows three whole
/// shelves with small covers, not two with bigger ones.
const SIZES: [(u16, u16); 8] = [(10, 5), (8, 3), (7, 3), (6, 3), (5, 3), (7, 2), (6, 2), (5, 1)];

/// The smallest window width that gets shelves.
const MIN_WIDTH: u16 = 40;

/// Tiles that must fit across.
const MIN_ACROSS: u16 = 3;

/// The cover for a window, or `None` when the lines view must be used (too
/// narrow, or not even the smallest cover fits). `cell` is the pixel width and
/// height of one cell; the columns of a cover are rows * height / width,
/// rounded to an even number and at least 4, so the cover is square in pixels
/// whatever the font. An unknown cell (a zero) counts as 10x20. The smallest
/// cover asks for a heading and one tile and a line of the next shelf.
pub fn tile_for(width: u16, height: u16, cell: (u16, u16)) -> Option<Tile> {
    if width < MIN_WIDTH {
        return None;
    }
    let (cw, ch) = if cell.0 == 0 || cell.1 == 0 { (10u32, 20u32) } else { (u32::from(cell.0), u32::from(cell.1)) };
    SIZES.iter().find_map(|&(rows, shelves_seen)| {
        let cols = ((u32::from(rows) * ch + cw) / (2 * cw) * 2).max(4);
        let cols = u16::try_from(cols).ok()?;
        let tile = Tile { cover_cols: cols, cover_rows: rows };
        let h = u32::from(tile.height());
        // One shelf and a line of the next; else whole shelves with their blank lines (none after the last).
        let fits_down = if shelves_seen == 1 { 1 + h < u32::from(height) } else { (h + 3) * u32::from(shelves_seen) - 1 <= u32::from(height) };
        let fits_across = width / tile.width() >= MIN_ACROSS;
        (fits_down && fits_across).then_some(tile)
    })
}

/// The blank lines between a heading and its covers: one, unless the area is
/// tight (not room for a whole shelf with it and the next heading with its own).
pub fn spacer_for(tile: &Tile, height: u16) -> u16 {
    u16::from(u32::from(height) >= u32::from(tile.height()) + 4)
}

/// The lines one shelf takes from one heading to the next: the heading, the blank line under it (unless the
/// area is tight), the tile, and a blank line before the next heading.
pub fn band_for(tile: &Tile, height: u16) -> usize {
    usize::from(tile.height()) + 2 + usize::from(spacer_for(tile, height))
}

/// Which tiles of a shelf are in its window, and whether more is on either side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    /// Number of the first and last tile shown, counted from 1.
    pub first: usize,
    pub last: usize,
    pub total: usize,
    pub more_left: bool,
    pub more_right: bool,
}

/// Where the window of `across` tiles that starts at tile `offset` is in `shelf`.
pub fn position(shelf: &Shelf, offset: usize, across: usize) -> Position {
    let offset = offset.min(shelf.count.saturating_sub(1));
    let last = (offset + across.max(1)).min(shelf.count);
    Position { first: offset + 1, last, total: shelf.count, more_left: offset > 0, more_right: last < shelf.count }
}

/// One shelf: its heading row and its tiles `first..first + count`, all
/// indexes into the flat list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shelf {
    pub heading: usize,
    pub first: usize,
    pub count: usize,
    /// False for tiles before any heading; `heading` is then equal to `first`.
    pub has_heading: bool,
}

/// Cuts the flat list into shelves. A heading starts one; tiles before any
/// heading make one with no heading; a heading with no tile after it is dropped.
pub fn shelves(rows: &[RowKind]) -> Vec<Shelf> {
    let mut out: Vec<Shelf> = Vec::new();
    let mut open: Option<Shelf> = None;
    for (i, kind) in rows.iter().enumerate() {
        match kind {
            RowKind::Heading => {
                out.extend(open.take().filter(|s| s.count > 0));
                open = Some(Shelf { heading: i, first: i + 1, count: 0, has_heading: true });
            }
            RowKind::Tile => match open.as_mut() {
                Some(s) => s.count += 1,
                None => open = Some(Shelf { heading: i, first: i, count: 1, has_heading: false }),
            },
        }
    }
    out.extend(open.filter(|s| s.count > 0));
    out
}

/// A key's meaning for the cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Left,
    Right,
    Up,
    Down,
    NextShelf,
    PrevShelf,
    Start,
    End,
    /// A screen of shelves down or up (the number of shelves to go), the same column.
    DownBy(usize),
    UpBy(usize),
    /// The first tile of the first shelf, the last tile of the last.
    Top,
    Bottom,
}

/// The shelf the cursor is in and its place in it; a heading counts as the
/// first tile; beyond the list counts as the last tile.
fn locate(shelves: &[Shelf], cursor: usize) -> Option<(usize, usize)> {
    let last = shelves.len().checked_sub(1)?;
    match shelves.iter().position(|s| cursor < s.first + s.count) {
        Some(n) => Some((n, cursor.saturating_sub(shelves[n].first))),
        None => Some((last, shelves[last].count.saturating_sub(1))),
    }
}

/// The new cursor, always on a tile when there is one. Sideways stays at the
/// ends of a shelf; up and down keep the column, or take the nearest tile
/// when the other shelf is shorter, and stay at the first and last shelf;
/// `Start` and `End` go to the first and last tile of the shelf; the shelf
/// moves go to the first tile of the next or previous shelf. With no shelves
/// the cursor is returned as it was.
pub fn step(shelves: &[Shelf], cursor: usize, mv: Move) -> usize {
    let Some((n, col)) = locate(shelves, cursor) else { return cursor };
    let at = |n: usize, col: usize| shelves[n].first + col.min(shelves[n].count.saturating_sub(1));
    match mv {
        Move::Left => at(n, col.saturating_sub(1)),
        Move::Right => at(n, col + 1),
        Move::Up => at(n.saturating_sub(1), col),
        Move::Down => at((n + 1).min(shelves.len() - 1), col),
        Move::NextShelf if n + 1 < shelves.len() => at(n + 1, 0),
        Move::NextShelf => at(n, col),
        Move::PrevShelf if n > 0 => at(n - 1, 0),
        Move::PrevShelf => at(n, col),
        Move::Start => at(n, 0),
        Move::End => at(n, usize::MAX),
        Move::DownBy(by) => at((n + by).min(shelves.len() - 1), col),
        Move::UpBy(by) => at(n.saturating_sub(by), col),
        Move::Top => at(0, 0),
        Move::Bottom => at(shelves.len() - 1, usize::MAX),
    }
}

/// What to draw: a flat row and the cell of its top left corner inside the
/// page area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    pub row: usize,
    pub x: u16,
    pub y: u16,
    pub heading: bool,
}

/// What the page remembers between frames, so that it moves only as much as
/// needed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scroll {
    /// The first shelf shown.
    pub top: usize,
    /// The first tile shown of each shelf, indexed by shelf.
    pub offsets: Vec<usize>,
}

/// Places the shelves in an area of `width` x `height` cells. The cursor's
/// shelf is kept in view (with one shelf above and below when at least three
/// fit), and the cursor's tile inside its shelf's window; other shelves keep
/// their remembered offset. Only tiles that fit completely are returned; a
/// shelf is returned only whole, with its heading, so no heading stands over
/// an empty area. Each shelf takes a heading line (blank when it has no
/// heading), a blank line when `spacer_for` says so, the tile height and a
/// blank line before the next heading (`band_for`).
/// The order is the drawing order.
///
/// With `paged` (sixel and iTerm2, where every picture is sent again whenever
/// the page moves) nothing moves by a step: the first tile of a shelf is a
/// multiple of the tiles across, and the first shelf shown is a multiple of
/// the shelves that fit, so a key press sends new pictures only when the
/// cursor crosses into the next page.
pub fn layout(shelves: &[Shelf], tile: &Tile, cursor: usize, width: u16, height: u16, paged: bool, scroll: &mut Scroll) -> Vec<Placed> {
    let mut placed = Vec::new();
    if shelves.is_empty() || width == 0 || height == 0 {
        return placed;
    }
    let (cursor_shelf, cursor_col) = locate(shelves, cursor).unwrap_or((0, 0));
    let gap = usize::from(spacer_for(tile, height));
    let band = band_for(tile, height);
    let across = usize::from(width / tile.width());
    // The last shelf needs no blank line after it.
    let visible = ((usize::from(height) + 1) / band).max(1);

    // Down the page: move only as far as the cursor's shelf (and its margin) needs.
    if paged {
        scroll.top = cursor_shelf / visible * visible;
    } else {
        let margin_up = usize::from(visible >= 3 && cursor_shelf > 0);
        let margin_down = usize::from(visible >= 3 && cursor_shelf + 1 < shelves.len());
        let mut top = scroll.top.min(shelves.len() - 1);
        if cursor_shelf < top + margin_up {
            top = cursor_shelf - margin_up;
        }
        if cursor_shelf + margin_down >= top + visible {
            top = cursor_shelf + margin_down + 1 - visible;
        }
        scroll.top = top.min(shelves.len().saturating_sub(visible)).min(cursor_shelf);
    }

    // Along each shelf.
    scroll.offsets.resize(shelves.len(), 0);
    for (s, off) in shelves.iter().zip(scroll.offsets.iter_mut()) {
        *off = if paged {
            (*off).min(s.count.saturating_sub(1)) / across.max(1) * across.max(1)
        } else {
            (*off).min(s.count.saturating_sub(across.max(1)))
        };
    }
    if across > 0 {
        let off = &mut scroll.offsets[cursor_shelf];
        if paged {
            *off = cursor_col.checked_div(across).unwrap_or(0) * across;
        } else if cursor_col < *off {
            *off = cursor_col;
        } else if cursor_col >= *off + across {
            *off = cursor_col + 1 - across;
        }
    }

    for (n, shelf) in shelves.iter().enumerate().skip(scroll.top) {
        let y = (n - scroll.top) * band;
        if y >= usize::from(height) {
            break;
        }
        let Ok(y16) = u16::try_from(y) else { break };
        // Whole shelves only: no heading over an empty area.
        if y + band - 1 > usize::from(height) {
            break;
        }
        if shelf.has_heading {
            placed.push(Placed { row: shelf.heading, x: 0, y: y16, heading: true });
        }
        let off = scroll.offsets[n];
        for k in 0..across.min(shelf.count.saturating_sub(off)) {
            let x = k * usize::from(tile.width());
            if let (Ok(x), Ok(ty)) = (u16::try_from(x), u16::try_from(y + 1 + gap)) {
                placed.push(Placed { row: shelf.first + off + k, x, y: ty, heading: false });
            }
        }
    }
    placed
}

/// The row of the tile under a cell (the mouse), if any; a heading or a blank
/// cell gives none.
pub fn tile_at(placed: &[Placed], x: u16, y: u16, tile: &Tile) -> Option<usize> {
    placed.iter().filter(|p| !p.heading).find(|p| {
        x >= p.x && u32::from(x) < u32::from(p.x) + u32::from(tile.width()) && y >= p.y && u32::from(y) < u32::from(p.y) + u32::from(tile.height())
    }).map(|p| p.row)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A list of shelves with the given tile counts, each after a heading.
    fn rows_of(counts: &[usize]) -> Vec<RowKind> {
        counts.iter().flat_map(|&c| std::iter::once(RowKind::Heading).chain(std::iter::repeat_n(RowKind::Tile, c))).collect()
    }

    fn tile_rows(rows: &[RowKind]) -> Vec<usize> {
        rows.iter().enumerate().filter(|(_, k)| **k == RowKind::Tile).map(|(i, _)| i).collect()
    }

    #[test]
    fn sizes_of_the_design_table() {
        for ((w, body), (cols, rows)) in [((80, 17), (10, 5)), ((120, 33), (10, 5)), ((200, 53), (16, 8)), ((300, 90), (20, 10))] {
            assert_eq!(tile_for(w, body, (10, 20)), Some(Tile { cover_cols: cols, cover_rows: rows }), "{w}x{body}");
        }
        assert_eq!(Tile { cover_cols: 10, cover_rows: 5 }.width(), 11);
        assert_eq!(Tile { cover_cols: 10, cover_rows: 5 }.height(), 8, "cover and three text lines");
    }

    #[test]
    fn no_shelves_when_too_small() {
        assert_eq!(tile_for(39, 100, (10, 20)), None);
        assert_eq!(tile_for(80, 9, (10, 20)), None);
        assert_eq!(tile_for(0, 0, (0, 0)), None);
        assert_eq!(tile_for(40, 9, (10, 20)), None, "a small shelf and a line of the next need 10 lines");
        assert!(tile_for(40, 10, (10, 20)).is_some());
    }

    #[test]
    fn covers_stay_square_in_pixels() {
        for cell in [(8u16, 16u16), (10, 20), (14, 29)] {
            for (w, h) in [(80, 17), (120, 33), (200, 53), (300, 90)] {
                let t = tile_for(w, h, cell).expect("fits");
                let (pw, ph) = (f64::from(t.cover_cols) * f64::from(cell.0), f64::from(t.cover_rows) * f64::from(cell.1));
                assert!((pw / ph - 1.0).abs() <= 0.05, "{cell:?} {t:?}");
                assert!(t.cover_cols.is_multiple_of(2) && t.cover_cols >= 4);
            }
        }
    }

    #[test]
    fn the_list_is_cut_into_shelves() {
        use RowKind::{Heading as H, Tile as T};
        assert_eq!(shelves(&[]), []);
        assert_eq!(shelves(&[H, H]), []);
        let got = shelves(&[T, T, H, H, T, H]);
        assert_eq!(got, [
            Shelf { heading: 0, first: 0, count: 2, has_heading: false },
            Shelf { heading: 3, first: 4, count: 1, has_heading: true },
        ]);
        assert_eq!(shelves(&rows_of(&[3, 2]))[1], Shelf { heading: 4, first: 5, count: 2, has_heading: true });
    }

    #[test]
    fn the_cursor_moves_by_column_and_stays_at_the_ends() {
        let rows = rows_of(&[3, 1, 4]);
        let s = shelves(&rows); // headings 0, 4, 6; tiles 1-3, 5, 7-10
        assert_eq!(step(&s, 2, Move::Left), 1);
        assert_eq!(step(&s, 1, Move::Left), 1);
        assert_eq!(step(&s, 3, Move::Right), 3);
        assert_eq!(step(&s, 2, Move::Down), 5, "nearest tile in a shorter shelf");
        assert_eq!(step(&s, 5, Move::Down), 7);
        assert_eq!(step(&s, 9, Move::Up), 5);
        assert_eq!(step(&s, 3, Move::Up), 3);
        assert_eq!(step(&s, 10, Move::Down), 10);
        assert_eq!(step(&s, 8, Move::NextShelf), 8, "last shelf stays");
        assert_eq!(step(&s, 3, Move::PrevShelf), 3, "first shelf stays");
        assert_eq!(step(&s, 2, Move::NextShelf), 5);
        assert_eq!(step(&s, 9, Move::PrevShelf), 5);
        assert_eq!(step(&s, 9, Move::Start), 7);
        assert_eq!(step(&s, 8, Move::End), 10);
        assert_eq!(step(&s, 0, Move::Right), 2, "a heading counts as the first tile");
        assert_eq!(step(&s, 4, Move::Down), 7, "heading of the middle shelf is its first tile, Down keeps column 0");
        assert_eq!(step(&s, 99, Move::Left), 9, "beyond the list counts as the last tile");
        assert_eq!(step(&[], 5, Move::Down), 5);
    }

    #[test]
    fn every_tile_is_reachable_and_the_cursor_never_leaves_the_list() {
        for counts in [vec![1], vec![5], vec![3, 1, 4], vec![2, 2, 2, 2], vec![1, 7, 1, 7, 3]] {
            let rows = rows_of(&counts);
            let s = shelves(&rows);
            let tiles = tile_rows(&rows);
            let mut seen = std::collections::BTreeSet::new();
            let mut stack = vec![tiles[0]];
            while let Some(c) = stack.pop() {
                if !seen.insert(c) {
                    continue;
                }
                for mv in [Move::Right, Move::Down] {
                    let n = step(&s, c, mv);
                    assert!(n < rows.len() && rows[n] == RowKind::Tile, "{counts:?} {c} {mv:?} -> {n}");
                    stack.push(n);
                }
            }
            assert_eq!(seen.into_iter().collect::<Vec<_>>(), tiles, "{counts:?}");
        }
    }

    #[test]
    fn layout_keeps_the_cursor_in_view_inside_the_area_without_overlap() {
        let counts = [12, 3, 20, 1, 9, 9, 15];
        let rows = rows_of(&counts);
        let s = shelves(&rows);
        let tiles = tile_rows(&rows);
        for (w, h) in [(80u16, 17u16), (120, 33), (200, 53), (60, 16), (45, 20), (200, 100)] {
            let Some(tile) = tile_for(w, h, (10, 20)) else { continue };
            for &start in &[tiles[0], tiles[tiles.len() / 2], *tiles.last().expect("tiles")] {
                let mut scroll = Scroll::default();
                let mut cursor = start;
                for (i, mv) in [Move::Right, Move::Right, Move::Down, Move::Down, Move::Left, Move::Up, Move::End, Move::NextShelf, Move::Start].iter().cycle().take(60).enumerate() {
                    cursor = step(&s, cursor, *mv);
                    let placed = layout(&s, &tile, cursor, w, h, false, &mut scroll);
                    let after_first = scroll.clone();
                    let again = layout(&s, &tile, cursor, w, h, false, &mut scroll);
                    assert_eq!(placed, again, "deterministic {w}x{h} step {i}");
                    assert_eq!(after_first, scroll, "scroll settled {w}x{h} step {i}");
                    assert!(placed.iter().any(|p| p.row == cursor && !p.heading), "cursor {cursor} placed at {w}x{h} step {i}");
                    let heading = s.iter().find(|x| cursor >= x.first && cursor < x.first + x.count).expect("shelf").heading;
                    assert!(placed.iter().any(|p| p.heading && p.row == heading), "heading of the cursor's shelf");
                    for p in &placed {
                        let (pw, ph) = if p.heading { (1, 1) } else { (tile.width(), tile.height()) };
                        assert!(u32::from(p.x) + u32::from(pw) <= u32::from(w) && u32::from(p.y) + u32::from(ph) <= u32::from(h), "inside {p:?}");
                    }
                    let tiles_placed: Vec<&Placed> = placed.iter().filter(|p| !p.heading).collect();
                    for (a, pa) in tiles_placed.iter().enumerate() {
                        for pb in &tiles_placed[a + 1..] {
                            let apart = pa.x + tile.width() <= pb.x || pb.x + tile.width() <= pa.x || pa.y + tile.height() <= pb.y || pb.y + tile.height() <= pa.y;
                            assert!(apart, "overlap {pa:?} {pb:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn layout_moves_only_as_far_as_needed_and_remembers_other_shelves() {
        let rows = rows_of(&[10, 10, 10, 10, 10]);
        let s = shelves(&rows);
        let tile = Tile { cover_cols: 10, cover_rows: 5 }; // 11 wide, 8 high, band 8 + heading + spacer
        let (w, h) = (33, 32); // 3 across, 3 whole shelves, each with its blank lines: band 11
        let mut scroll = Scroll::default();
        let p = layout(&s, &tile, s[0].first, w, h, false, &mut scroll);
        assert_eq!(scroll.top, 0);
        assert_eq!(p.iter().filter(|p| !p.heading).count(), 9);
        // Go right in shelf 0 up to tile 4: window moves just enough.
        let p = layout(&s, &tile, s[0].first + 4, w, h, false, &mut scroll);
        assert_eq!(scroll.offsets[0], 2);
        assert_eq!(p.iter().find(|p| p.row == s[0].first + 4).map(|p| p.x), Some(22));
        // Down to shelf 1 and 2: shelf 1 is kept with a margin, no scroll yet.
        layout(&s, &tile, s[1].first + 4, w, h, false, &mut scroll);
        assert_eq!(scroll.top, 0);
        layout(&s, &tile, s[2].first, w, h, false, &mut scroll);
        assert_eq!(scroll.top, 1, "shelf 3 exists, so shelf 2 keeps one shelf of margin below");
        layout(&s, &tile, s[3].first, w, h, false, &mut scroll);
        assert_eq!(scroll.top, 2);
        layout(&s, &tile, s[0].first + 4, w, h, false, &mut scroll);
        assert_eq!(scroll.top, 0);
        assert_eq!(scroll.offsets[0], 2, "remembered");
        assert_eq!(scroll.offsets[1], 2, "remembered");
    }

    #[test]
    fn a_cut_shelf_is_not_drawn_at_all() {
        let rows = rows_of(&[4, 4]);
        let s = shelves(&rows);
        let tile = Tile { cover_cols: 10, cover_rows: 5 };
        let mut scroll = Scroll::default();
        let p = layout(&s, &tile, s[0].first, 44, 12, false, &mut scroll); // band 10, second heading at 10, its tiles would end at 20
        assert!(!p.iter().any(|p| p.row >= s[1].heading), "no heading over an empty area");
        assert!(p.iter().any(|p| p.heading && p.row == s[0].heading));
    }

    #[test]
    fn a_heading_is_never_placed_without_its_tiles_and_a_blank_line_ends_every_shelf() {
        let rows = rows_of(&[9, 9, 9, 9, 9, 9, 9]);
        let s = shelves(&rows);
        for (w, body) in [(120u16, 33u16), (200, 53), (120, 34), (200, 54)].into_iter().chain((20..=60).map(|h| (120, h))).chain((20..=60).map(|h| (200, h))) {
            let Some(tile) = tile_for(w, body, (10, 20)) else { continue };
            for cursor in [s[0].first, s[3].first, s[6].first + 8] {
                let placed = layout(&s, &tile, cursor, w, body, false, &mut Scroll::default());
                for p in placed.iter().filter(|p| p.heading) {
                    let shelf = s.iter().find(|x| x.heading == p.row).expect("shelf");
                    assert!(placed.iter().any(|t| !t.heading && t.row >= shelf.first && t.row < shelf.first + shelf.count), "a heading without tiles at {w}x{body}: {p:?}");
                }
                // The next heading is two lines below the last text line of the shelf before: one blank line.
                let mut heads: Vec<u16> = placed.iter().filter(|p| p.heading).map(|p| p.y).collect();
                heads.sort_unstable();
                for pair in heads.windows(2) {
                    let tile_y = placed.iter().filter(|p| !p.heading && p.y > pair[0] && p.y < pair[1]).map(|p| p.y).max().expect("tile");
                    assert_eq!(pair[1], tile_y + tile.height() + 1, "a blank line before the next heading at {w}x{body}");
                }
            }
        }
    }

    #[test]
    fn three_whole_shelves_at_120x40_and_200x60() {
        let s = shelves(&rows_of(&[9, 9, 9, 9, 9]));
        for (w, body, shelves_seen) in [(120u16, 33u16, 3usize), (200, 53, 3)] {
            let tile = tile_for(w, body, (10, 20)).expect("fits");
            let placed = layout(&s, &tile, s[0].first, w, body, false, &mut Scroll::default());
            assert_eq!(placed.iter().filter(|p| p.heading).count(), shelves_seen, "{w}x{body} {tile:?}");
        }
    }

    #[test]
    fn mouse_finds_the_tile_under_a_cell() {
        let rows = rows_of(&[4]);
        let s = shelves(&rows);
        let tile = Tile { cover_cols: 10, cover_rows: 5 };
        let mut scroll = Scroll::default();
        let p = layout(&s, &tile, 1, 44, 10, false, &mut scroll);
        assert_eq!(tile_at(&p, 0, 0, &tile), None, "heading line");
        assert_eq!(tile_at(&p, 0, 1, &tile), Some(1));
        assert_eq!(tile_at(&p, 10, 8, &tile), Some(1), "blank column and the last text line belong to the tile");
        assert_eq!(tile_at(&p, 11, 1, &tile), Some(2));
        assert_eq!(tile_at(&p, 43, 9, &tile), None);
        assert_eq!(tile_at(&p, 5, 9, &tile), None);
    }

    #[test]
    fn a_blank_line_separates_the_heading_from_the_covers_unless_the_area_is_tight() {
        let s = shelves(&rows_of(&[4, 4]));
        let tile = Tile { cover_cols: 10, cover_rows: 5 }; // 8 high
        assert_eq!(spacer_for(&tile, 11), 0);
        assert_eq!(spacer_for(&tile, 12), 1);
        let tile_y = |height| {
            let p = layout(&s, &tile, 1, 44, height, false, &mut Scroll::default());
            (p.iter().find(|p| p.heading).map(|p| p.y), p.iter().find(|p| !p.heading).map(|p| p.y))
        };
        assert_eq!(tile_y(17), (Some(0), Some(2)), "heading, blank line, covers");
        assert_eq!(tile_y(11), (Some(0), Some(1)), "tight: no blank line");
        let p = layout(&s, &tile, 1, 44, 25, false, &mut Scroll::default());
        assert_eq!(p.iter().find(|p| p.heading && p.row == s[1].heading).map(|p| p.y), Some(11), "the next shelf starts after heading, blank line, tile and a blank line");
    }

    #[test]
    fn the_position_of_a_window_in_a_shelf() {
        let shelf = Shelf { heading: 0, first: 1, count: 24, has_heading: true };
        assert_eq!(position(&shelf, 0, 8), Position { first: 1, last: 8, total: 24, more_left: false, more_right: true });
        assert_eq!(position(&shelf, 2, 8), Position { first: 3, last: 10, total: 24, more_left: true, more_right: true });
        assert_eq!(position(&shelf, 16, 8), Position { first: 17, last: 24, total: 24, more_left: true, more_right: false });
        assert_eq!(position(&Shelf { count: 5, ..shelf }, 0, 8), Position { first: 1, last: 5, total: 5, more_left: false, more_right: false });
        assert_eq!(position(&shelf, 99, 0).last, 24, "nothing panics on silly input");
    }

    #[test]
    fn paged_shelves_move_by_whole_pages_only() {
        let counts = [24, 5, 17, 8, 30, 3, 9];
        let rows = rows_of(&counts);
        let s = shelves(&rows);
        let tile = Tile { cover_cols: 10, cover_rows: 5 }; // 11 wide
        let (w, h) = (44u16, 21u16); // 4 across, band 10: 2 shelves
        let (across, visible) = (4usize, 2usize);
        let mut scroll = Scroll::default();
        let mut cursor = tile_rows(&rows)[0];
        let mut tops = std::collections::BTreeSet::new();
        let mut shifted = 0;
        for (i, mv) in [Move::Right, Move::Right, Move::Down, Move::Right, Move::Down, Move::End, Move::Up, Move::Left, Move::NextShelf, Move::Start].iter().cycle().take(200).enumerate() {
            cursor = step(&s, cursor, *mv);
            let before = scroll.offsets.clone();
            let placed = layout(&s, &tile, cursor, w, h, true, &mut scroll);
            assert!(scroll.top.is_multiple_of(visible), "top {} step {i}", scroll.top);
            tops.insert(scroll.top);
            for (n, off) in scroll.offsets.iter().enumerate() {
                assert!(off.is_multiple_of(across), "shelf {n} offset {off} step {i}");
            }
            if before.len() == scroll.offsets.len() && before != scroll.offsets {
                shifted += 1;
                let moved = before.iter().zip(&scroll.offsets).filter(|(a, b)| a != b).count();
                assert_eq!(moved, 1, "only the cursor's shelf turns its page");
            }
            assert!(placed.iter().any(|p| p.row == cursor && !p.heading), "cursor {cursor} in view step {i}");
            let again = layout(&s, &tile, cursor, w, h, true, &mut scroll);
            assert_eq!(placed, again);
        }
        assert!(tops.len() > 1 && shifted > 1, "the test did move: {tops:?} {shifted}");
        // The smooth mode, same keys, ends at offsets that are not whole pages.
        let mut smooth = Scroll::default();
        let mut c = tile_rows(&rows)[0];
        for _ in 0..3 {
            c = step(&s, c, Move::Right);
            layout(&s, &tile, c, w, h, false, &mut smooth);
        }
        assert_eq!(smooth.offsets[0], 0);
        c = step(&s, c, Move::Right);
        layout(&s, &tile, c, w, h, false, &mut smooth);
        assert_eq!(smooth.offsets[0], 1, "smooth: one step");
        let mut paged = Scroll::default();
        layout(&s, &tile, c, w, h, true, &mut paged);
        assert_eq!(paged.offsets[0], 4, "paged: the whole next page");
    }

    #[test]
    fn empty_and_zero_sizes_do_not_panic() {
        let tile = Tile { cover_cols: 10, cover_rows: 5 };
        let mut scroll = Scroll::default();
        assert!(layout(&[], &tile, 0, 80, 24, false, &mut scroll).is_empty());
        let s = shelves(&rows_of(&[3]));
        for (w, h) in [(0, 0), (0, 24), (80, 0), (5, 5), (11, 8), (10, 100)] {
            let _ = layout(&s, &tile, 99, w, h, false, &mut scroll);
            let _ = layout(&s, &tile, 99, w, h, true, &mut scroll);
        }
        let none = Tile { cover_cols: 0, cover_rows: 0 };
        let _ = layout(&s, &none, 1, 80, 24, false, &mut scroll);
        let _ = layout(&s, &none, 1, 80, 24, true, &mut scroll);
        assert_eq!(tile_at(&[], 0, 0, &tile), None);
    }
}
