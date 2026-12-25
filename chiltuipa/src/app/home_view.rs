//! The home page as shelves: what the keys and the mouse do to them.
//!
//! The page stays one flat list of rows (`Rows::Mixed`, the cursor is an index);
//! shelves are only a way to lay out and draw it (`ui/shelves.rs`, with the
//! plain arithmetic in `chilpa-home`). So Enter, the screen reader and the plain
//! lines keep working, and every move here ends as `Page::move_to`.
//!
//! Invariants: nothing is done unless the last frame drew shelves (`shelf.tile`
//! is set by the drawing and cleared at the start of every frame), so a key is
//! never taken by a view that is not on screen; the choice of view is kept in
//! chiltuipa's own config and never in Chilpa's settings; with the screen
//! reader mode on the view is lines whatever was chosen.

use super::{App, Item, Rows};
use chilpa_api::navigation::Screen;
use chilpa_home::{Move, Placed, RowKind, Scroll, Tile, View};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;

/// Where the mouse map's list of tiles lives: a column no real thing is in. The pointer is
/// translated into it (`App::shelf_pointer`), because the map knows lists of lines only.
pub(crate) const VIRTUAL_X: u16 = u16::MAX - 1;

/// What the last frame drew of the shelves.
#[derive(Default)]
pub struct Drawn {
    pub scroll: Scroll,
    /// The size of a tile while shelves are on screen; none when the page is drawn as lines.
    pub tile: Option<Tile>,
    pub placed: Vec<Placed>,
    pub area: Rect,
}

impl App {
    /// The view the home page is in now: lines in the screen reader mode.
    pub fn home_view(&self) -> View {
        if self.reader.on { View::Lines } else { self.config.home_view }
    }

    /// Whether shelves are on screen and take the keys.
    fn shelves_on(&self) -> bool {
        self.shelf.tile.is_some()
            && self.command.is_none()
            && self.tabs.current().screen == Screen::Home
            && self.queue.is_none()
            && self.sheet.is_none()
            && self.menu.is_none()
            && !self.immersive
            && !self.page_over()
    }

    /// The shelves of the rows the page has now.
    fn shelf_list(&mut self) -> Vec<chilpa_home::Shelf> {
        match &self.page().rows {
            Rows::Mixed(items) => chilpa_home::shelves(&items.iter().map(|i| if matches!(i, Item::Heading(_)) { RowKind::Heading } else { RowKind::Tile }).collect::<Vec<_>>()),
            _ => Vec::new(),
        }
    }

    fn shelf_step(&mut self, mv: Move) {
        let shelves = self.shelf_list();
        let page = self.page();
        let to = chilpa_home::step(&shelves, page.cursor, mv);
        page.move_to(to, 1);
        self.pointer.still = false;
    }

    /// The keys of the shelves; true when one was taken. Enter and everything else are the list's.
    pub(super) fn shelf_key(&mut self, event: &KeyEvent) -> bool {
        if !self.shelves_on() || !(event.modifiers - KeyModifiers::SHIFT).is_empty() {
            return false;
        }
        let mv = match event.code {
            KeyCode::Left | KeyCode::Char('h') => Move::Left,
            KeyCode::Right | KeyCode::Char('l') => Move::Right,
            KeyCode::Up | KeyCode::Char('k') => Move::Up,
            KeyCode::Down | KeyCode::Char('j') => Move::Down,
            KeyCode::Tab if event.modifiers.is_empty() => Move::NextShelf,
            KeyCode::BackTab => Move::PrevShelf,
            KeyCode::Home => Move::Start,
            KeyCode::End => Move::End,
            _ => return false,
        };
        self.notice.clear();
        self.shelf_step(mv);
        true
    }

    /// The wheel, turned vertically by `rows` notches (down positive): a shelf a notch.
    pub(super) fn shelf_wheel(&mut self, rows: i32) -> bool {
        if !self.shelves_on() {
            return false;
        }
        for _ in 0..rows.unsigned_abs() {
            self.shelf_step(if rows > 0 { Move::Down } else { Move::Up });
        }
        true
    }

    /// A sideways wheel, or the wheel with Shift: along the shelf. True when it was one.
    pub(super) fn shelf_sideways(&mut self, event: &crossterm::event::MouseEvent) -> bool {
        use crossterm::event::MouseEventKind as K;
        if !self.shelves_on() {
            return false;
        }
        let shift = event.modifiers.contains(KeyModifiers::SHIFT);
        let mv = match event.kind {
            K::ScrollLeft => Move::Left,
            K::ScrollRight => Move::Right,
            K::ScrollUp if shift => Move::Left,
            K::ScrollDown if shift => Move::Right,
            _ => return false,
        };
        self.shelf_step(mv);
        true
    }

    /// A press on a tile as a press on that row of the virtual list the drawing put in the map; a press
    /// elsewhere on the shelves (a heading, a gap) as one on nothing.
    pub(super) fn shelf_pointer(&self, pointer: chilpa_mouse::Pointer) -> chilpa_mouse::Pointer {
        let area = self.shelf.area;
        if self.shelf.tile.is_none() || !area.contains((pointer.x, pointer.y).into()) {
            return pointer;
        }
        let row = self.shelf.tile.and_then(|tile| chilpa_home::tile_at(&self.shelf.placed, pointer.x - area.x, pointer.y - area.y, &tile));
        match row.and_then(|row| u16::try_from(row).ok()) {
            Some(row) => chilpa_mouse::Pointer { x: VIRTUAL_X, y: row, ..pointer },
            None => chilpa_mouse::Pointer { x: u16::MAX, y: u16::MAX, ..pointer },
        }
    }

    /// `v` on the home page: the next view, said, and kept for the next start. In the screen reader
    /// mode the view is lines and stays so; the key says that.
    pub(super) fn home_view_key(&mut self, event: &KeyEvent) -> bool {
        let on_home = self.tabs.current().screen == Screen::Home && self.queue.is_none() && self.sheet.is_none() && self.menu.is_none() && !self.immersive && !self.page_over();
        if !on_home || event.code != KeyCode::Char('v') || !event.modifiers.is_empty() {
            return false;
        }
        if !self.reader.on {
            self.config.home_view = self.config.home_view.next();
        }
        // Literals, so that the extractor sees every text.
        self.notice = match self.home_view() {
            View::Shelves => self.api.t("Home: shelves"),
            View::Columns => self.api.t("Home: columns"),
            View::Lines => self.api.t("Home: lines"),
        };
        if !self.reader.on {
            if let Err(why) = self.config.save() {
                self.notice = why;
            }
        }
        true
    }
}
