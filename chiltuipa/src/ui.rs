//! What is drawn. Text in the terminal's own colors, with the accent and the
//! status colors of the theme chosen in Chilpa.

use crate::app::{App, Item, Rows};
use crate::cells::Depth;
use chilpa_api::format::clock;
use chilpa_api::navigation::Screen;
use chilpa_api::Repeat;
use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph},
    Frame,
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// Under this many columns there is no room beside the list.
const BESIDE_FROM: u16 = 64;
/// The cover next to what plays, in cells.
const THUMB: (u16, u16) = (8, 4);

/// Puts the terminal cursor at the start of a row. A screen reader follows the cursor, so it must sit
/// on the selected row of a list (#99). The one place that does this.
fn focus(frame: &mut Frame, row: Rect) {
    let x = (row.x + 2).min(row.right().saturating_sub(1));
    frame.set_cursor_position((x, row.y));
}

struct Look {
    accent: Style,
    dim: Style,
    chosen: Style,
    good: Style,
    changed: Style,
    bad: Style,
}

impl Look {
    fn of(app: &App) -> Look {
        let dim = Style::new().add_modifier(Modifier::DIM);
        let bold = Style::new().add_modifier(Modifier::BOLD);
        let Some(depth) = app.terminal.colors else {
            return Look { accent: bold, dim, chosen: Style::new().add_modifier(Modifier::REVERSED), good: bold, changed: Style::new(), bad: bold };
        };
        let theme = app.api.theme(app.terminal.dark);
        let color = |token: &str| {
            let c = theme.color(token)?;
            let level = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            Some(match depth {
                Depth::True => Color::Rgb(level(c.r), level(c.g), level(c.b)),
                Depth::Indexed => Color::Indexed(16 + 36 * cube(level(c.r)) + 6 * cube(level(c.g)) + cube(level(c.b))),
            })
        };
        let front = |token| color(token).map_or(bold, |c| Style::new().fg(c));
        let chosen = match (color("accent"), color("text.onAccent")) {
            (Some(back), Some(text)) => Style::new().bg(back).fg(text),
            _ => Style::new().add_modifier(Modifier::REVERSED),
        };
        Look { accent: front("accent"), dim, chosen, good: front("status.positive"), changed: front("status.warning"), bad: front("status.negative") }
    }
}

fn cube(v: u8) -> u8 {
    if v < 48 { 0 } else if v < 115 { 1 } else { (v - 35) / 40 }
}

/// Text from tags, servers and plugins as it may be drawn: no control characters, no
/// bidirectional controls (U+202A-202E, U+2066-2069, U+200E, U+200F, U+061C) and no invisible
/// zero-width format characters (U+200B, U+2060, U+FEFF). U+200C and U+200D stay: emoji and some
/// scripts need them.
pub fn plain(text: &str) -> String {
    text.chars().filter(|c| !c.is_control() && !matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{200E}' | '\u{200F}' | '\u{061C}' | '\u{200B}' | '\u{2060}' | '\u{FEFF}')).collect()
}

/// `text` in exactly `width` columns, cut with an ellipsis. The width is that of the string as
/// the terminal draws it, not the sum of single characters (an emoji with a variation selector).
pub fn fit(text: &str, width: usize) -> String {
    let text = plain(text);
    let whole = text.width() <= width;
    let room = width.saturating_sub(usize::from(!whole));
    let mut out = String::new();
    let mut used = 0;
    for c in text.chars() {
        let mut next = out.clone();
        next.push(c);
        let wide = next.width();
        if wide > room {
            break;
        }
        out = next;
        used = wide;
    }
    if !whole && width > 0 {
        out.push('…');
        used += 1;
    }
    out.push_str(&" ".repeat(width.saturating_sub(used)));
    out
}

pub fn draw(frame: &mut Frame, app: &mut App) {
    let look = Look::of(app);
    app.drawn.clear();
    let area = frame.area();
    if area.width < 20 || area.height < 8 {
        frame.render_widget(Paragraph::new("chiltuipa needs 20x8"), area);
        return;
    }
    let input = u16::from(app.command.is_some());
    // The line with the keys needs room to be worth its row.
    let keyline = u16::from(app.config.keyline && area.height >= 14);
    let [top, body, bar, hint, line] = Layout::vertical([Constraint::Length(1), Constraint::Min(1), Constraint::Length(1 + THUMB.1), Constraint::Length(keyline), Constraint::Length(input)]).areas(area);
    if app.immersive && app.sheet.is_none() && app.command.is_none() {
        return immersive(frame, app, &look, area);
    }
    tabs(frame, app, &look, top);
    if app.sheet.is_some() {
        sheet(frame, app, &look, body);
    } else {
        page(frame, app, &look, body);
    }
    player(frame, app, &look, bar);
    if keyline > 0 {
        let text = app.hints();
        frame.render_widget(Line::styled(fit(&format!(" {text}"), usize::from(hint.width)), look.dim), hint);
    }
    if app.command.is_some() {
        command(frame, app, &look, line, body);
    }
}

fn tabs(frame: &mut Frame, app: &mut App, look: &Look, area: Rect) {
    let mut spans = vec![Span::styled(" Chiltuipa ", look.accent.add_modifier(Modifier::BOLD))];
    let active = app.tabs.active();
    for (at, route) in app.tabs.routes().iter().enumerate() {
        let (name, _) = app.api.tab_label(route);
        // A search is named by what was typed, not by where it looks.
        let name = if route.screen == Screen::Search { format!("/ {}", route.key.split_once(' ').map_or(route.key.as_str(), |(_, text)| text)) } else { name };
        let name = format!(" {} ", fit(&name, name.width().min(24)));
        let shown = at == active && app.queue.is_none();
        spans.push(Span::styled(name, if shown { look.chosen } else { look.dim }));
    }
    if app.queue.is_some() {
        spans.push(Span::styled(" Queue ", look.chosen));
    }
    if !app.filter_text.is_empty() {
        spans.push(Span::styled(format!("  filter {}", app.filter_text), look.accent));
    }
    frame.render_widget(Line::from(spans), area);
}

fn page(frame: &mut Frame, app: &mut App, look: &Look, body: Rect) {
    let mut list = body;
    // The cover is as tall as the page and never more than half of it.
    let (cell_w, cell_h) = app.gallery.kind().cell();
    let rows = body.height.saturating_sub(2);
    let square = (u32::from(rows) * u32::from(cell_h) / u32::from(cell_w.max(1))) as u16;
    let columns = square.min(body.width / 2 - 2);
    let art = !matches!(app.gallery.kind(), crate::art::Kind::Off);
    if body.width >= BESIDE_FROM && rows >= 6 && (art || app.lyrics) {
        list.width = body.width - columns - 2;
        let side = Rect::new(list.right() + 1, body.y, columns, body.height);
        if app.lyrics { lyrics(frame, app, look, side) } else { cover(frame, app, look, side, rows) }
    } else if app.lyrics {
        return lyrics(frame, app, look, body);
    }
    rows_of(frame, app, look, list);
    menu(frame, app, look, list);
}

fn picture(frame: &mut Frame, app: &mut App, path: &str, area: Rect) -> Option<Rect> {
    let at = app.gallery.get(path, area.width, area.height)?.draw(area, frame.buffer_mut());
    app.drawn.push((path.to_string(), at));
    Some(at)
}

fn cover(frame: &mut Frame, app: &mut App, look: &Look, area: Rect, rows: u16) {
    let (path, title, under) = app.beside();
    let room = Rect { height: rows, ..area };
    let bottom = match picture(frame, app, &path, room) {
        Some(at) => at.bottom(),
        None => {
            let word = if path.is_empty() && !title.is_empty() { "no cover" } else { "" };
            frame.render_widget(Line::styled(word, look.dim).centered(), Rect { y: room.y + room.height / 2, height: 1, ..room });
            room.bottom()
        }
    };
    let text = Rect { y: bottom, height: (area.bottom() - bottom).min(2), ..area };
    let lines = vec![Line::styled(fit(&title, title.width().min(area.width.into())), Modifier::BOLD), Line::styled(fit(&under, under.width().min(area.width.into())), look.dim)];
    frame.render_widget(Paragraph::new(lines).centered(), text);
}

fn rows_of(frame: &mut Frame, app: &mut App, look: &Look, area: Rect) {
    app.room = usize::from(area.height);
    let (height, width) = (usize::from(area.height), usize::from(area.width));
    let numbered = app.queue.is_none() && app.tabs.current().screen == Screen::Album;
    let playing = app.now.path.clone();
    let (scanning, screen) = (app.scan.clone(), app.tabs.current().screen);
    let page = app.page();
    let count = page.rows.len();
    let said = match &page.rows {
        Rows::Loading => Some("Reading the library…".to_string()),
        Rows::Failed(why) => Some(why.clone()),
        rows if rows.is_empty() && !scanning.is_empty() => Some(format!("Reading your music: {scanning}")),
        rows if rows.is_empty() && matches!(screen, Screen::Albums | Screen::Artists | Screen::Tracks | Screen::Library) =>
            Some("No music yet. Type :add ~/Music (or the folder you keep it in) to add it.".to_string()),
        rows if rows.is_empty() => Some("Nothing here".to_string()),
        _ => None,
    };
    if let Some(said) = said {
        frame.render_widget(Line::styled(format!(" {said}"), look.dim), Rect { height: 1, ..area });
        return;
    }
    // The cursor stays two rows off the edges, and a heading over the first
    // row stays with it.
    let margin = 2.min(height.saturating_sub(1) / 2);
    let top = page.top.min(page.cursor.saturating_sub(margin)).max((page.cursor + margin + 1).min(count).saturating_sub(height));
    page.top = top;
    let cursor = page.cursor;
    for line in 0..height.min(count - top) {
        let at = top + line;
        let Some(item) = app.item(at) else { continue };
        let row = Rect::new(area.x, area.y + line as u16, area.width, 1);
        let left;
        let (mut mark, mut under, mut right) = (" ", String::new(), String::new());
        let mut style = Style::new();
        match item {
            Item::Heading(name) => {
                frame.render_widget(Line::styled(fit(&format!(" {name}"), width), look.accent.add_modifier(Modifier::BOLD)), row);
                continue;
            }
            Item::Album(album) => {
                (left, under) = (album.title, album.artist);
                right = album.year.map(|y| y.to_string()).unwrap_or_default();
            }
            Item::Artist(artist) => {
                left = artist.name;
                right = app.api.tf("{} album", "{} albums", artist.album_count as i64, &[&artist.album_count.to_string()]);
            }
            Item::Track { row: track, .. } => {
                if track.path == playing { mark = "▶"; }
                if !track.available { style = look.dim; }
                left = if numbered && track.number > 0 { format!("{:>2}  {}", track.number, track.title) } else { track.title };
                if !numbered { under = track.artist; }
                let heart = if app.favorite(track.id) { "♥ " } else { "" };
                let stars = app.stars(track.id).compact();
                let stars = if stars.is_empty() { stars } else { format!("{stars} ") };
                right = format!("{stars}{heart}{}  {:>5}", if width >= 44 { track.quality.brief() } else { String::new() }, clock(track.duration_ms));
            }
            Item::Edition { label, detail, .. } => {
                left = label;
                right = detail;
            }
            Item::Source { title, detail, playable, .. } => {
                (left, under) = (title, detail);
                if !playable { style = look.dim; }
            }
            Item::Hit { title, detail, playable, .. } => {
                (left, under) = (title, detail);
                if !playable { style = look.dim; }
            }
        }
        let room = width.saturating_sub(3 + right.width() + 1);
        let name = left.width().min(room);
        let rest = room.saturating_sub(name);
        let under = if rest > 6 && !under.is_empty() { format!("  {}", fit(&under, rest - 2)) } else { " ".repeat(rest) };
        let (style, dim) = if at == cursor { (look.chosen, look.chosen) } else { (style, look.dim) };
        if at == cursor { focus(frame, row); }
        frame.render_widget(Line::from(vec![
            Span::styled(format!("{mark} "), if at == cursor { style } else { look.accent }),
            Span::styled(fit(&left, name), style),
            Span::styled(under, dim),
            Span::styled(format!(" {right} "), dim),
        ]), row);
    }
}

fn lyrics(frame: &mut Frame, app: &App, look: &Look, area: Rect) {
    let height = usize::from(area.height);
    if app.lyric_lines.is_empty() {
        frame.render_widget(Line::styled("No lyrics", look.dim).centered(), Rect { y: area.y + area.height / 2, height: 1, ..area });
        return;
    }
    let at = app.lyric_at.max(0) as usize;
    let top = at.saturating_sub(height / 2);
    let lines: Vec<Line> = app.lyric_lines.iter().enumerate().skip(top).take(height)
        .map(|(i, text)| Line::styled(fit(text, area.width.into()), if i as i32 == app.lyric_at { look.accent.add_modifier(Modifier::BOLD) } else { look.dim })).collect();
    frame.render_widget(Paragraph::new(lines), area);
}

fn progress(app: &App, look: &Look, width: usize) -> Line<'static> {
    if app.now.live {
        return Line::styled("Live", look.accent);
    }
    let (at, end) = (clock((app.now.seconds * 1000.0) as u64), clock((app.now.total * 1000.0) as u64));
    let room = width.saturating_sub(at.width() + end.width() + 2);
    // Half a cell is the finest step both ends of the line can draw.
    let halves = if app.now.total > 0.0 { ((app.now.seconds / app.now.total).clamp(0.0, 1.0) * (room * 2) as f64) as usize } else { 0 };
    let mut done = "━".repeat(halves / 2);
    if halves % 2 == 1 { done.push('╸'); }
    let left = room.saturating_sub(done.width());
    Line::from(vec![Span::raw(format!("{at} ")), Span::styled(done, look.accent), Span::styled("─".repeat(left), look.dim), Span::raw(format!(" {end}"))])
}

/// The facade's verdict on the samples, with a sign that needs no color.
fn verdict(app: &App, look: &Look) -> Span<'static> {
    let v = &app.verdict;
    match v.status.as_str() {
        "unchanged" => Span::styled(format!("● {}", v.summary), look.good),
        "processed" => Span::styled(format!("◐ {}: {}", v.summary, v.processing), look.changed),
        "" | "idle" => Span::raw(""),
        _ => Span::styled(format!("○ {}", v.summary), look.dim),
    }
}

fn transport(app: &App) -> String {
    let volume = if app.volume.locked { "volume fixed".into() } else if app.volume.muted { "muted".into() } else { format!("volume {}%", app.volume.percent) };
    let mut parts = vec![volume];
    if app.shuffle { parts.push("shuffle".into()); }
    match app.repeat {
        Repeat::Off => {}
        Repeat::All => parts.push("repeat all".into()),
        Repeat::One => parts.push("repeat one".into()),
    }
    if app.now.count > 0 { parts.push(format!("{}/{}", app.now.index + 1, app.now.count)); }
    parts.join(" · ")
}

fn sign(app: &App) -> &'static str {
    if !app.now.playing { "■" } else if app.now.paused { "‖" } else { "▶" }
}

fn player(frame: &mut Frame, app: &mut App, look: &Look, area: Rect) {
    frame.render_widget(Block::new().borders(Borders::TOP).border_style(look.dim), Rect { height: 1, ..area });
    let mut text = Rect { y: area.y + 1, height: area.height - 1, ..area };
    let path = app.now.artwork.clone();
    if area.width >= 50 && !matches!(app.gallery.kind(), crate::art::Kind::Off) && !path.is_empty() {
        // A sixel picture that ends on the last line scrolls the screen.
        let height = THUMB.1 - u16::from(app.gallery.kind().lingers());
        picture(frame, app, &path, Rect { width: THUMB.0, height, ..text });
        text = Rect { x: text.x + THUMB.0, width: text.width - THUMB.0, ..text };
    }
    text = Rect { x: text.x + 1, width: text.width - 2, ..text };
    let width = usize::from(text.width);
    let trouble = [if app.rating_waits() { &app.notice } else { &app.now.error }, &app.notice, &app.scan].into_iter().find(|s| !s.is_empty()).cloned().unwrap_or_default();
    let mut lines = vec![];
    if app.now.path.is_empty() {
        lines.push(Line::styled("Nothing playing", look.dim));
        lines.push(Line::raw(""));
    } else {
        let title = format!("{} {}", sign(app), app.now.title);
        let by = [&app.now.artist, &app.now.album].into_iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" · ");
        let rest = width.saturating_sub(title.width() + 2);
        lines.push(Line::from(vec![
            Span::styled(fit(&title, title.width().min(width)), Modifier::BOLD),
            Span::styled(format!("  {}", fit(&by, rest)), look.dim),
        ]));
        lines.push(progress(app, look, width));
    }
    let (device, route) = app.device.clone();
    let mut path = Vec::new();
    if app.now.playing {
        // Most important first: what is cut off on a narrow line is the route.
        let said = verdict(app, look);
        let source = format!("  {}", app.now.source);
        let left = width.saturating_sub(said.content.width() + source.width());
        path.push(said);
        path.push(Span::raw(source));
        path.push(Span::styled(fit(&format!(" → {}", if app.now.output.is_empty() { &route } else { &app.now.output }), left), look.dim));
    }
    lines.push(Line::from(path));
    let state = [transport(app), app.playing_marks()].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" · ");
    let rest = width.saturating_sub(state.width() + 2);
    let (last, style) = if trouble.is_empty() { (format!("{device} · {route}"), look.dim) } else { (trouble, look.bad) };
    if app.rating_waits() {
        // A question that waits comes first and alone: the rest of the line gives way, so it fits in 40 columns.
        lines.push(Line::styled(fit(&app.notice, width), look.accent.add_modifier(Modifier::BOLD)));
    } else {
        lines.push(Line::from(vec![Span::raw(state), Span::styled(format!("  {}", fit(&last, rest)), style)]));
    }
    let at = lines.len().saturating_sub(1) as u16;
    frame.render_widget(Paragraph::new(lines), text);
    if app.rating_waits() {
        // The prompt is what the listener is on; the next frame puts the cursor back on the row.
        frame.set_cursor_position((text.x, text.y + at.min(text.height.saturating_sub(1))));
    }
}

/// The cover as large as the window allows, and what plays.
fn immersive(frame: &mut Frame, app: &mut App, look: &Look, area: Rect) {
    let (cell_w, cell_h) = app.gallery.kind().cell();
    let wide = u32::from(area.width) * u32::from(cell_w) * 10 > u32::from(area.height) * u32::from(cell_h) * 13;
    let (art, text) = if wide {
        let columns = ((u32::from(area.height) * u32::from(cell_h) / u32::from(cell_w.max(1))) as u16).min(area.width.saturating_sub(26));
        (Rect { width: columns, ..area }, Rect { x: area.x + columns + 2, width: area.width - columns - 3, ..area })
    } else {
        let [art, text] = Layout::vertical([Constraint::Min(1), Constraint::Length(7)]).areas(area);
        (art, Rect { x: text.x + 1, width: text.width.saturating_sub(2), ..text })
    };
    let path = app.now.artwork.clone();
    let art = if app.gallery.kind().lingers() { Rect { height: art.height - 1, ..art } } else { art };
    picture(frame, app, &path, art);
    let width = usize::from(text.width);
    let one = |s: &str| fit(s, width);
    let mut lines = vec![
        Line::styled(one(&app.now.title), Modifier::BOLD),
        Line::raw(one(&app.now.artist)),
        Line::styled(one(&app.now.album), look.dim),
        progress(app, look, width),
        Line::from(verdict(app, look)),
        Line::styled(one(&format!("{} → {}", app.now.source, app.now.output)), look.dim),
        Line::styled(one(&transport(app)), look.dim),
    ];
    if wide {
        lines.insert(3, Line::raw(""));
        lines.insert(5, Line::raw(""));
        let height = (lines.len() as u16).min(text.height);
        let text = Rect { y: text.y + (text.height - height) / 2, height, ..text };
        frame.render_widget(Paragraph::new(lines), text);
    } else {
        frame.render_widget(Paragraph::new(lines), text);
    }
}

fn sheet(frame: &mut Frame, app: &mut App, look: &Look, area: Rect) {
    let Some(sheet) = &app.sheet else { return };
    let block = Block::new().borders(Borders::TOP).border_style(look.dim).title(format!(" {} ", sheet.title));
    let inside = block.inner(area);
    frame.render_widget(block, area);
    let wide = sheet.lines.iter().map(|(key, _)| key.width()).max().unwrap_or(0).min(usize::from(area.width) / 2);
    let lines: Vec<Line> = sheet.lines.iter().skip(sheet.top).take(inside.height.into())
        .map(|(key, said)| if key.is_empty() && sheet.lines.iter().any(|(k, _)| k.is_empty()) && !said.contains("  ") && !said.contains(':') {
            Line::styled(format!(" {said}"), look.accent.add_modifier(Modifier::BOLD))
        } else {
            Line::from(vec![Span::styled(format!("   {}", fit(key, wide)), look.accent), Span::raw(format!("  {said}"))])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), inside);
    app.room = usize::from(inside.height);
}

fn menu(frame: &mut Frame, app: &App, look: &Look, area: Rect) {
    let Some(menu) = &app.menu else { return };
    let width = (menu.entries.iter().map(|(_, text)| text.width()).max().unwrap_or(0) as u16 + 4).min(area.width);
    let height = (menu.entries.len() as u16 + 2).min(area.height);
    let at = Rect::new(area.x + (area.width - width) / 2, area.y + (area.height - height) / 2, width, height);
    frame.render_widget(Clear, at);
    let block = Block::bordered().border_style(look.accent);
    let inside = block.inner(at);
    frame.render_widget(block, at);
    let lines: Vec<Line> = menu.entries.iter().enumerate()
        .map(|(i, (_, text))| Line::styled(fit(&format!(" {text}"), inside.width.into()), if i == menu.cursor { look.chosen } else { Style::new() })).collect();
    frame.render_widget(Paragraph::new(lines), inside);
}

fn command(frame: &mut Frame, app: &App, look: &Look, area: Rect, over: Rect) {
    let Some(line) = &app.command else { return };
    let before = app.focus().command_column.unwrap_or(0);
    let mut spans = vec![Span::styled(":", look.accent), Span::raw(line.text.clone())];
    if !line.error.is_empty() {
        spans.push(Span::styled(format!("  {}", line.error), look.bad));
    }
    frame.render_widget(Line::from(spans), area);
    frame.set_cursor_position((area.x + 1 + before.min(area.width.saturating_sub(2)), area.y));
    // Six, as the desktop shows, over the list and never over a cover.
    let first = line.choice.map_or(0, |at| at.saturating_sub(5));
    let choices: Vec<Line> = line.choices.iter().enumerate().skip(first).take(6)
        .map(|(i, text)| Line::styled(fit(&format!(" :{text}"), 36), if Some(i) == line.choice { look.chosen } else { look.dim })).collect();
    let height = (choices.len() as u16).min(over.height);
    if line.error.is_empty() && height > 0 {
        let at = Rect { y: over.bottom() - height, height, width: 36.min(over.width), x: over.x };
        frame.render_widget(Clear, at);
        frame.render_widget(Paragraph::new(choices), at);
    }
}

#[cfg(test)]
mod tests {
    use super::{fit, plain};
    use unicode_width::UnicodeWidthStr;

    #[test]
    fn text_fills_its_columns_whatever_its_width() {
        assert_eq!(fit("abc", 5), "abc  ");
        assert_eq!(fit("abcdef", 4), "abc…");
        assert_eq!(fit("夜の庭園", 5), "夜の…", "two columns a sign");
        assert_eq!(fit("夜の庭園", 6), "夜の… ");
        assert_eq!(fit("a\u{1b}[31mb", 8), "a[31mb  ", "a tag cannot steer the terminal");
    }

    #[test]
    fn bidirectional_and_zero_width_controls_are_not_drawn() {
        assert_eq!(fit("\u{202e}", 1), " ");
        assert_eq!(fit("flip \u{202e}gnp.exe", 12), "flip gnp.exe ");
        for c in ['\u{202a}', '\u{202d}', '\u{2066}', '\u{2069}', '\u{200e}', '\u{200f}', '\u{061c}', '\u{200b}', '\u{2060}', '\u{feff}'] {
            assert_eq!(plain(&format!("a{c}b")), "ab", "U+{:04X}", c as u32);
        }
        assert_eq!(plain("\u{1f468}\u{200d}\u{1f469}"), "\u{1f468}\u{200d}\u{1f469}", "a joiner stays: emoji need it");
    }

    #[test]
    fn width_is_counted_for_the_string_not_each_character() {
        assert_eq!(fit("\u{2764}\u{fe0f}", 2), "\u{2764}\u{fe0f}");
        for text in ["\u{2764}\u{fe0f}\u{2764}\u{fe0f}x", "a\u{2764}\u{fe0f}b", "\u{1f468}\u{200d}\u{1f469}ab"] {
            for width in 0..8 {
                assert_eq!(fit(text, width).width(), width, "{text:?} in {width}");
            }
        }
    }
}
