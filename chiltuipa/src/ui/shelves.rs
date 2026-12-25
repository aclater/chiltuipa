//! The home page as shelves of covers.
//!
//! The rows are the page's own flat list; `chilpa-home` decides where each tile
//! goes (plain arithmetic, tested there) and this draws it: a cover, the title
//! and the artist under it, a heading over each shelf. A cover that is not
//! ready, or that does not exist, is a frame of plain characters with the first
//! letter of the title, so the layout never shifts while covers come in.
//!
//! The cursor tile is drawn bold in reverse video with a marker, and has a bar in the
//! blank cells at either side of its cover, so it is not told by colour alone. The heading of a shelf
//! that goes on says where the window is ("‹ 3-10 of 24 ›"); on sixel and iTerm2 the shelves
//! move by whole pages.
//!
//! Invariants: nothing is drawn outside the body; only pictures made of text cells
//! (kitty, characters) are cut by its lower edge, sixel and iTerm2 pictures lie over the text
//! and are drawn whole or not at all; nothing is drawn in screen reader mode or with
//! no art, where the page is the list of lines.

use super::{fit, picture_top, Look};
use crate::app::{App, Item, Rows};
use chilpa_api::navigation::Screen;
use crate::shelf_layout::Tile;
use crate::views::View;
use ratatui::{
    layout::Rect,
    style::Modifier,
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};

/// The tile size if the page is to be drawn as shelves in `body`.
pub(super) fn wanted(app: &App, body: Rect) -> Option<Tile> {
    if app.tabs.current().screen != Screen::Home || app.lyrics || app.queue.is_some() || app.reader.on || app.home_view() != View::Shelves {
        return None;
    }
    if matches!(app.gallery.kind(), crate::art::Kind::Off) {
        return None;
    }
    let rows = app.pages.get(&app.tabs.visit())?;
    if !matches!(&rows.rows, Rows::Mixed(items) if items.iter().any(|i| !matches!(i, Item::Heading(_)))) {
        return None;
    }
    // The last line of the body is the line of the cursor's tile (`sentence_of`).
    crate::shelf_layout::tile_for(body.width, body.height.saturating_sub(1), app.gallery.kind().cell(), !app.gallery.kind().lingers())
}

/// The reason of a Discover tile: a third small line under it.
fn note_of(item: &Item) -> &str {
    match item {
        Item::Found { why, .. } => why,
        _ => "",
    }
}

/// The tile under the cursor as one line, whole and in words: the shelf, the title, the artist, the reason.
/// The terminal's cursor sits on this line, so a screen reader that follows the cursor speaks all of it.
fn sentence_of(heading: &str, item: &Item) -> String {
    let (_, title, under) = words(item);
    let mut out = String::new();
    if !heading.trim().is_empty() {
        out.push_str(&format!("{}. ", heading.trim()));
    }
    out.push_str(&[title.trim(), under.trim()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", "));
    if !note_of(item).trim().is_empty() {
        out.push_str(&format!(". {}.", note_of(item).trim()));
    }
    out
}

/// A title cut into two lines of `width` columns: at a space when there is one in the first line.
fn split_title(title: &str, width: usize) -> (String, String) {
    let chars: Vec<char> = title.chars().collect();
    if chars.len() <= width {
        return (title.to_string(), String::new());
    }
    let cut = chars[..width].iter().rposition(|c| *c == ' ').filter(|at| *at > 0).unwrap_or(width);
    (chars[..cut].iter().collect(), chars[cut..].iter().collect::<String>().trim_start().to_string())
}

/// What a tile shows: the cover's file, the title and the line under it.
fn words(item: &Item) -> (String, String, String) {
    match item {
        Item::Album(album) | Item::Found { album, .. } => (album.artwork_path.clone(), album.title.clone(), album.artist.clone()),
        Item::Track { row, .. } | Item::Pick { row, .. } => (row.artwork_path.clone(), row.title.clone(), row.artist.clone()),
        Item::Artist(artist) => (artist.artwork_path.clone(), artist.name.clone(), String::new()),
        Item::Playlist { name, detail, .. } => (String::new(), name.clone(), detail.clone()),
        Item::Weekly { name, detail, cover, .. } => (cover.clone(), name.clone(), detail.clone()),
        Item::Heading(name) => (String::new(), name.clone(), String::new()),
        Item::Source { title, detail, .. } | Item::Hit { title, detail, .. } => (String::new(), title.clone(), detail.clone()),
        Item::Silent(_) | Item::Edition { .. } => (String::new(), String::new(), String::new()),
    }
}

/// The frame for a cover that is not there: plain characters, the first letter in the middle.
fn frame_of(title: &str, columns: u16, rows: u16) -> Vec<Line<'static>> {
    let letter = title.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect::<String>()).unwrap_or_else(|| "?".into());
    let inner = usize::from(columns.saturating_sub(2));
    let edge = format!("+{}+", "-".repeat(inner));
    (0..rows).map(|line| {
        if line == 0 || line + 1 == rows {
            return Line::raw(edge.clone());
        }
        let middle = line == rows / 2;
        let body = if middle { format!("{letter:^inner$}") } else { " ".repeat(inner) };
        Line::raw(format!("|{body}|"))
    }).collect()
}

/// The right end of a heading: where the window of the shelf is, "‹ 3-10 of 24 ›". The arrows tell
/// that more is on that side; the numbers do it without them (and without colour). Nothing when the
/// whole shelf is shown.
fn where_in(shelf: &crate::shelf_layout::Shelf, offset: usize, across: usize) -> String {
    let at = crate::shelf_layout::position(shelf, offset, across);
    if !at.more_left && !at.more_right {
        return String::new();
    }
    let (first, last, total) = (at.first.to_string(), at.last.to_string(), at.total.to_string());
    // Two literal texts, so that the extractor sees both.
    let range = if at.first == at.last { chilpa_i18n::t_args("{} of {}", &[&first, &total]) } else { chilpa_i18n::t_args("{}-{} of {}", &[&first, &last, &total]) };
    format!("{} {range} {}", if at.more_left { "‹" } else { " " }, if at.more_right { "›" } else { " " })
}

/// Marks the cursor's tile with a bar along each side of its cover, in the columns between the tiles, which hold
/// nothing else. Nothing is drawn over the cover, so pictures stay whole and the layout does not move.
fn mark(frame: &mut Frame, look: &Look, body: Rect, cover: Rect) {
    let style = look.accent.add_modifier(Modifier::BOLD);
    for y in cover.top()..cover.bottom() {
        if cover.right() < body.right() {
            frame.render_widget(Line::styled("▌", style), Rect::new(cover.right(), y, 1, 1));
        }
        if cover.x > body.x {
            frame.render_widget(Line::styled("▐", style), Rect::new(cover.x - 1, y, 1, 1));
        }
    }
}

pub(super) fn draw(frame: &mut Frame, app: &mut App, look: &Look, body: Rect, tile: Tile) {
    let items: Vec<Item> = match app.pages.get(&app.tabs.visit()).map(|page| &page.rows) {
        Some(Rows::Mixed(items)) => items.clone(),
        _ => return,
    };
    let cursor = app.page().cursor;
    // The last line of the body is for the line of the cursor's tile; the shelves have the rest.
    let note_at = body.bottom().saturating_sub(1);
    let body = Rect::new(body.x, body.y, body.width, body.height.saturating_sub(1));
    // A picture that is text cells coloured to carry its number shows nothing without colour: a lettered frame then.
    let pictures = !(app.gallery.kind().in_colour() && app.config.theme.shown(app.terminal.colors) == crate::ui::theme::Theme::None);
    let kinds: Vec<crate::shelf_layout::RowKind> = items.iter().map(|i| if matches!(i, Item::Heading(_)) { crate::shelf_layout::RowKind::Heading } else { crate::shelf_layout::RowKind::Tile }).collect();
    let shelves = crate::shelf_layout::shelves(&kinds);
    // Sixel and iTerm2 pictures are sent again whenever the page moves: those move by whole pages.
    let paged = app.gallery.kind().lingers();
    let placed = crate::shelf_layout::layout(&shelves, &tile, cursor, body.width, body.height, paged, &mut app.shelf.scroll);
    let across = usize::from(tile.across);
    app.room = tile.visible(body.height);
    app.shelf.tile = Some(tile);
    app.shelf.placed = placed.clone();
    app.shelf.area = body;
    // The mouse map knows lists of lines; tiles are reached through a virtual one (see `shelf_pointer`).
    let count = items.len().min(usize::from(u16::MAX));
    app.pointer.map.list = Some(chilpa_mouse::List { area: chilpa_mouse::Area::new(crate::app::VIRTUAL_X, 0, 1, count as u16), first: 0, count });
    for p in &placed {
        let Some(item) = items.get(p.row) else { continue };
        let (x, y) = (body.x + p.x, body.y + p.y);
        if p.heading {
            if let Item::Heading(name) = item {
                let place = shelves.iter().position(|s| s.heading == p.row).map(|n| where_in(&shelves[n], app.shelf.scroll.offsets.get(n).copied().unwrap_or(0), across)).unwrap_or_default();
                let area = Rect::new(body.x + tile.left, y, body.width.saturating_sub(2 * tile.left), 1);
                let room = usize::from(area.width).saturating_sub(Span::raw(place.as_str()).width() + usize::from(!place.is_empty()));
                let line = Line::from(vec![
                    Span::styled(fit(name, room), look.accent.add_modifier(Modifier::BOLD)),
                    Span::styled(if place.is_empty() { String::new() } else { format!(" {place}") }, look.dim),
                ]);
                frame.render_widget(line, area);
            }
            continue;
        }
        let (path, title, under) = words(item);
        let cover = Rect::new(x, y, tile.cover_cols, tile.cover_rows);
        // A shelf the lower edge cuts shows the upper part of its covers.
        let seen = Rect { height: tile.cover_rows.min(p.lines), ..cover };
        if !pictures || picture_top(frame, app, &path, cover, seen.height).is_none() {
            frame.render_widget(Paragraph::new(frame_of(&title, tile.cover_cols, tile.cover_rows)).style(look.dim), seen);
        }
        let chosen = p.row == cursor;
        // The text may use the gap but for its last column, so it never touches the text of the next tile.
        let width = usize::from(tile.width().min(body.right().saturating_sub(x)).saturating_sub(1).max(1));
        // The title in as many lines as there are for it, the artist right under it; the reason is in the line at the bottom.
        let (first, rest) = if tile.text > 2 { split_title(&title, width) } else { (title.clone(), String::new()) };
        let (bold, dim) = if chosen { (look.chosen.add_modifier(Modifier::BOLD | Modifier::REVERSED), look.chosen) } else { (ratatui::style::Style::new().add_modifier(Modifier::BOLD), look.dim) };
        let texts = [(first, bold), (rest, bold), (under, dim)];
        let left = p.lines.saturating_sub(tile.cover_rows).min(tile.text);
        for (line, (text, style)) in (0..left).zip(texts.into_iter().filter(|(text, _)| !text.is_empty())) {
            let text = fit(&text, width).trim_end().to_string();
            // The mark of the cursor is as wide as the cover, or as a text that goes on into the gap.
            let wide = u16::try_from(Span::raw(text.as_str()).width()).unwrap_or(0).max(tile.cover_cols);
            frame.render_widget(Line::styled(text, style), Rect::new(x, y + tile.cover_rows + line, wide, 1));
        }
        if chosen {
            mark(frame, look, body, seen);
            if x > body.x {
                frame.render_widget(Line::styled("▸", look.accent.add_modifier(Modifier::BOLD)), Rect::new(x - 1, y + tile.cover_rows, 1, 1));
            }
        }
    }
    if let Some(item) = items.get(cursor) {
        let heading = shelves.iter().find(|s| cursor >= s.heading && cursor < s.first + s.count).and_then(|s| match items.get(s.heading) { Some(Item::Heading(name)) => Some(name.clone()), _ => None }).unwrap_or_default();
        let line = Rect::new(body.x + tile.left, note_at, body.width.saturating_sub(tile.left), 1);
        frame.render_widget(Line::styled(fit(&sentence_of(&heading, item), usize::from(line.width)), Modifier::BOLD), line);
        // The cursor stands after the last letter: a screen reader finds the line, no letter is under a block.
        let end = u16::try_from(Span::raw(sentence_of(&heading, item)).width()).unwrap_or(u16::MAX).min(line.width.saturating_sub(1));
        frame.set_cursor_position((line.x + end, note_at));
    }
}
