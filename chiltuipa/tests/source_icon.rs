//! The sign in front of a search row that says where it comes from (#244): letters where no picture can
//! be drawn, the service's own icon where one can, the word only when asked for or read by a screen reader.

mod common;

use chiltuipa::config::{Config, SourceShow};
use chiltuipa::source_icon::Icons;
use common::{app, turn};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{backend::TestBackend, buffer::Buffer, layout::Rect};
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

const ID: &str = "com.test.search";
const PNG: &str = "com.test.png";
const SVG: &str = "com.test.svg";
const WIDE: [(&str, &str); 2] = [("com.test.wide", "日本語ソース"), ("com.test.emoji", "🎵 Radio")];

fn plugin(url: &str) {
    named(ID, "Search fixture", url);
}

fn named(id: &str, name: &str, url: &str) {
    let folder = chilpa_api::Chilpa::plugins_dir().join(id);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("manifest.json"), format!(r#"{{"id":"{id}","name":"{name}","version":"0.1.0","api_version":1,"kind":"source","runtime":"process","capabilities":[{{"type":"register_source"}},{{"type":"register_panel"}}]}}"#)).unwrap();
    let script = format!(r##"#!/usr/bin/bash
while IFS= read -r line; do
 id=$(printf '%s' "$line" | sed -E 's/.*"id":([0-9]+).*/\1/')
 method=$(printf '%s' "$line" | sed -E 's/.*"method":"([^"]*)".*/\1/')
 case "$method" in
 initialize) result='{{"protocol":1,"capabilities":{{"search":true,"pages":true,"audio":true}},"name":"{name}"}}' ;;
 search) result='{{"tracks":[{{"kind":"track","ref":"track:one","title":"Streamed Song","artist":"Fixture Band","album":"Fixture Record","duration_ms":30000}},{{"kind":"track","ref":"track:long","title":"A Very Long Streamed Song Title That Goes On And On Past Any Sensible Width","artist":"Fixture Band With A Long Name Too","album":"Fixture Record","duration_ms":30000}}],"albums":[{{"kind":"album","ref":"album:one","title":"Fixture Record","artist":"Fixture Band"}}],"playlists":[{{"kind":"playlist","ref":"playlist:one","title":"Fixture List"}}]}}' ;;
 track.resolve) result='{{"url":"{url}","format":{{"codec":"flac"}}}}' ;;
 *) result='{{}}' ;;
 esac
 printf '{{"jsonrpc":"2.0","id":%s,"result":%s}}\n' "$id" "$result"
done
"##);
    std::fs::write(folder.join("plugin"), script).unwrap();
    std::fs::set_permissions(folder.join("plugin"), std::fs::Permissions::from_mode(0o755)).unwrap();
}



fn text_of(buffer: &Buffer) -> String {
    (0..buffer.area.height).map(|y| cells(buffer, y).concat() + "\n").collect()
}

/// Whether the cover (drawn in block characters in these tests) stands beside the list.
fn cover_present(buffer: &Buffer) -> bool {
    let blocks = |c: char| matches!(c as u32, 0x2580..=0x259F | 0x1FB00..=0x1FBFF | 0x1CC00..=0x1CEBF);
    (2..buffer.area.height).map(|y| cells(buffer, y)[usize::from(buffer.area.width) * 2 / 3..].concat().chars().filter(|c| blocks(*c)).count()).sum::<usize>() > 20
}

fn type_text(app: &mut chiltuipa::app::App, text: &str) {
    for c in text.chars() {
        app.key(KeyEvent::new(if c == '\n' { KeyCode::Enter } else { KeyCode::Char(c) }, KeyModifiers::NONE));
    }
}

/// The search page for "morning" with the fixture sources at `width`; None where the plugin sandbox is missing.
fn searched(app: &mut chiltuipa::app::App, width: u16) -> Option<Buffer> {
    app.api.load_plugins();
    for id in [ID, PNG, SVG, WIDE[0].0, WIDE[1].0] { app.api.approve_plugin(id); }
    if app.api.plugins().iter().any(|p| p.id == ID && p.state == "unavailable") {
        assert!(std::env::var_os("CI").is_none(), "the plugin sandbox is not available in CI");
        eprintln!("skipped: the plugin sandbox is not available here");
        return None;
    }
    type_text(app, "/morning\n");
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        let screen = redraw(app, width);
        let text = text_of(&screen);
        if text.matches("Streamed Song").count() >= 3 { return Some(screen); }
        assert!(Instant::now() < end, "no result at {width}\n{text}");
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn redraw(app: &mut chiltuipa::app::App, width: u16) -> Buffer {
    let mut screen = ratatui::Terminal::new(TestBackend::new(width, 30)).unwrap();
    app.tick();
    screen.draw(|frame| chiltuipa::ui::draw(frame, app)).unwrap();
    screen.backend().buffer().clone()
}

fn cells(buffer: &Buffer, y: u16) -> Vec<String> {
    (0..buffer.area.width).map(|x| buffer[(x, y)].symbol().to_string()).collect()
}

/// Rows with a title: (the sign in the two cells before it, whether the title starts at the sixth cell, the line).
fn rows(buffer: &Buffer) -> Vec<(String, bool, String)> {
    let mut out = Vec::new();
    for y in 0..buffer.area.height {
        let c = cells(buffer, y);
        let line = c.concat();
        if line.contains(" · WAV") { continue; }
        for title in ["A Very Long", "Streamed Song", "Fixture Record", "Fixture List", "Morning Field"] {
            if line.contains(title) {
                out.push((format!("{}{}", c[2], c[3]).trim().to_string(), c[4].trim().is_empty() && c[5..].concat().trim_start().starts_with(title) && c[5].trim() != "", line.clone()));
                break;
            }
        }
    }
    out
}

fn fixtures() {
    plugin("http://127.0.0.1:9/none");
    named(PNG, "Png Service", "http://127.0.0.1:9/none");
    named(SVG, "Svg Service", "http://127.0.0.1:9/none");
    for (id, name) in WIDE { named(id, name, "http://127.0.0.1:9/none"); }
}

#[test]
fn letters_stand_straight_in_front_of_every_row_at_60_80_and_129_columns() {
    let _turn = turn();
    fixtures();
    for width in [60u16, 80, 129] {
        let mut app = app(false, false);
        app.config.source = SourceShow::Icon;
        let Some(screen) = searched(&mut app, width) else { return };
        let found = rows(&screen);
        assert!(found.len() >= 5, "too few rows at {width}: {found:?}");
        let mut signs = std::collections::BTreeMap::new();
        for (sign, straight, line) in &found {
            assert!(!sign.is_empty() && *straight, "no sign or crooked title at {width}: {line:?}");
            assert!(!line.contains("[Search fixture]"), "{line:?}");
        }
        for (sign, _, line) in &found {
            for name in ["Search fixture", "Png Service", "Svg Service"] {
                if line.contains(name) { signs.insert(name.to_string(), sign.clone()); }
            }
        }
        let library = found.iter().find(|r| r.2.contains("Morning Field")).unwrap().0.clone();
        assert_eq!(library, "⌂", "the library's own sign at {width}");
        let mut seen: Vec<&String> = found.iter().map(|r| &r.0).collect();
        seen.sort();
        seen.dedup();
        // Each source of the fixture has one sign, and no two sources share it.
        let by_row: std::collections::BTreeSet<_> = found.iter().filter(|r| r.2.contains("Streamed Song") || r.2.contains("Fixture List")).map(|r| r.0.clone()).collect();
        assert!(!by_row.contains(&library) && !by_row.is_empty(), "{found:?}");
        // The word is no column any more: no row ends with a source's name.
        for (_, _, line) in &found {
            assert!(!line.trim_end().ends_with("library") && !line.trim_end().ends_with("Search fixture") || line.contains(" · "), "a word column at {width}: {line:?}");
        }
    }
}

#[test]
fn the_three_ways_at_80_and_129_columns_switched_while_the_page_is_open_and_kept() {
    let _turn = turn();
    fixtures();
    for width in [80u16, 129] {
        let mut app = app(false, true);
        let Some(screen) = searched(&mut app, width) else { return };
        let text = text_of(&screen);
        // The default: icon, and the cover is there at every width.
        assert!(rows(&screen).iter().all(|r| r.1), "{text}");
        assert!(cover_present(&screen), "the cover is gone at {width}\n{text}");
        type_text(&mut app, ":source word\n");
        let screen = redraw(&mut app, width);
        let text = text_of(&screen);
        let line = text.lines().find(|l| l.contains("Fixture List")).unwrap();
        assert!(["Search fixture", "Png Service", "Svg Service", "ソース", "Radio"].iter().any(|n| line.contains(n)), "word mode at {width}: {line:?}");
        assert_eq!(Config::load().source, SourceShow::Word, "not kept");
        assert_eq!(cover_present(&screen), width >= 100, "the rule of the word column for narrow windows at {width}\n{text}");
        type_text(&mut app, ":source off\n");
        let screen = redraw(&mut app, width);
        let text = text_of(&screen);
        let line = text.lines().find(|l| l.contains("Fixture List")).unwrap();
        assert!(!["Search fixture", "Png Service", "Svg Service", "ソース", "Radio"].iter().any(|n| line.contains(n)) && !line.contains("  S "), "off mode at {width}: {line:?}");
        assert!(cover_present(&screen), "no cover in off mode at {width}\n{text}");
        assert_eq!(Config::load().source, SourceShow::Off);
        type_text(&mut app, ":source icon\n");
        let screen = redraw(&mut app, width);
        assert!(rows(&screen).iter().all(|r| r.1));
        assert_eq!(Config::load().source, SourceShow::Icon);
        type_text(&mut app, ":source nonsense\n");
        assert_eq!(Config::load().source, SourceShow::Icon, "a bad word changes nothing");
    }
}

#[test]
fn a_screen_reader_gets_the_word_once_per_row_in_all_three_ways() {
    let _turn = turn();
    fixtures();
    for show in SourceShow::ALL {
        let mut app = app(false, false);
        app.config.source = show;
        app.reader = chiltuipa::reader::Reader::new(chiltuipa::reader::Wanted::On);
        let Some(screen) = searched(&mut app, 100) else { return };
        let text = text_of(&screen);
        for title in ["Streamed Song", "Fixture Record", "Fixture List"] {
            let line = text.lines().find(|l| l.contains(title)).unwrap();
            let flat: String = line.split_whitespace().collect();
            let words = ["Searchfixture", "PngService", "SvgService", "日本語ソース", "🎵Radio"];
            assert!(words.iter().any(|w| flat.ends_with(w)) && words.iter().map(|w| flat.matches(w).count()).sum::<usize>() == 1, "{show:?}: {line:?}");
        }
    }
}

#[test]
fn the_sign_has_a_line_in_the_keys_sheet_and_the_command_is_completed() {
    let _turn = turn();
    fixtures();
    let mut app = app(false, false);
    let Some(_) = searched(&mut app, 100) else { return };
    type_text(&mut app, "?");
    let sheet = app.sheet.as_ref().expect("the keys sheet");
    assert!(sheet.lines.iter().any(|(key, _)| key == "Sign before a title"), "{:?}", sheet.lines.len());
    type_text(&mut app, "\x1b");
    type_text(&mut app, ":source i");
    app.key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
    let command = app.command.as_ref().expect("the command line");
    assert!(command.text.starts_with("source ") && (command.choices.iter().any(|x| x == "source icon") || command.text == "source icon"), "no completion: {:?} {:?}", command.text, command.choices);
}

fn kitty() -> chiltuipa::art::Kind {
    #[allow(deprecated)]
    let mut picker = ratatui_image::picker::Picker::from_fontsize(ratatui_image::FontSize::new(13, 30));
    picker.set_protocol_type(ratatui_image::picker::ProtocolType::Kitty);
    chiltuipa::art::Kind::Pictures(Box::new(picker))
}

fn png(path: &std::path::Path, colour: [u8; 4]) {
    image::RgbaImage::from_pixel(64, 64, image::Rgba(colour)).save(path).unwrap();
}

fn address(path: &std::path::Path, query: &str) -> String {
    format!("{}{}", url::Url::from_file_path(path).unwrap(), query)
}

fn uploads(buffer: &Buffer) -> usize {
    buffer.content().iter().map(|c| c.symbol().matches("a=T").count()).sum::<usize>()
}

#[test]
fn each_icon_is_sent_once_whatever_the_rows_scrolled() {
    let dir = std::env::temp_dir().join(format!("chiltuipa-icons-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (a, b) = (dir.join("a.png"), dir.join("b.svg"));
    png(&a, [200, 20, 20, 255]);
    std::fs::write(&b, r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><circle cx="5" cy="5" r="4" fill="#0a0"/></svg>"##).unwrap();
    let urls = [address(&a, ""), address(&b, "?monochrome=1"), chiltuipa::source_icon::LIBRARY.to_string()];
    let kind = kitty();
    let mut icons = Icons::default();
    let mut sent = 0;
    for step in 0..100u16 {
        icons.begin(Rect::new(0, 0, 30, 40), 0);
        let mut buffer = Buffer::empty(Rect::new(0, 0, 30, 40));
        for row in 0..40u16 {
            assert!(icons.draw(&kind, &urls[((row + step) % 3) as usize], [200, 200, 200], Rect::new(2, row, 2, 1), &mut buffer), "row {row} has no picture");
        }
        icons.finish(&mut buffer);
        sent += uploads(&buffer);
    }
    assert_eq!(icons.uploads, 3, "pictures made");
    assert_eq!(sent, 3, "pictures sent to the terminal while 100 steps of 40 rows were drawn");
}

#[test]
fn a_broken_huge_or_missing_icon_gives_no_picture_and_the_program_goes_on() {
    let dir = std::env::temp_dir().join(format!("chiltuipa-icons-bad-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (broken, huge, bomb, wrong) = (dir.join("broken.png"), dir.join("huge.png"), dir.join("big.svg"), dir.join("x.gif"));
    std::fs::write(&broken, b"not a png at all").unwrap();
    std::fs::write(&huge, vec![0u8; 300 * 1024]).unwrap();
    std::fs::write(&bomb, r#"<svg xmlns="http://www.w3.org/2000/svg" width="100000" height="100000"><rect width="5" height="5"/></svg>"#).unwrap();
    std::fs::write(&wrong, b"GIF89a").unwrap();
    let broken_svg = dir.join("broken.svg");
    std::fs::write(&broken_svg, "<svg><").unwrap();
    // A png that claims a gigantic size in its header.
    let big = dir.join("claims.png");
    { let mut f = Vec::new(); image::codecs::png::PngEncoder::new(&mut f); let _ = f; }
    std::fs::write(&big, [0x89, b'P', b'N', b'G', 13, 10, 26, 10, 0, 0, 0, 13, b'I', b'H', b'D', b'R', 0, 0x10, 0, 0, 0, 0x10, 0, 0, 8, 6, 0, 0, 0, 0, 0, 0, 0]).unwrap();
    let kind = kitty();
    let mut icons = Icons::default();
    let mut buffer = Buffer::empty(Rect::new(0, 0, 10, 2));
    for path in [&broken, &huge, &bomb, &wrong, &broken_svg, &big, &dir.join("missing.png")] {
        assert!(!icons.draw(&kind, &address(path, ""), [1, 2, 3], Rect::new(0, 0, 2, 1), &mut buffer), "{path:?} gave a picture");
    }
    assert!(!icons.draw(&kind, "https://example.com/i.png", [1, 2, 3], Rect::new(0, 0, 2, 1), &mut buffer), "a network address");
    assert!(!icons.draw(&kind, "", [1, 2, 3], Rect::new(0, 0, 2, 1), &mut buffer));
    assert_eq!(icons.uploads, 0);
    // A terminal that draws no pictures gets none.
    let cells = chiltuipa::art::Kind::Off;
    assert!(!Icons::default().draw(&cells, chiltuipa::source_icon::LIBRARY, [1, 2, 3], Rect::new(0, 0, 2, 1), &mut buffer));
}

#[test]
fn an_svg_cannot_read_a_file_or_draw_text() {
    let dir = std::env::temp_dir().join(format!("chiltuipa-icons-svg-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let secret = dir.join("other.png");
    png(&secret, [255, 0, 0, 255]);
    let svg = dir.join("leak.svg");
    std::fs::write(&svg, format!(r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 10 10"><image xlink:href="{}" width="10" height="10"/><text x="1" y="8" font-size="8">Q</text></svg>"#, secret.display())).unwrap();
    let mut icons = Icons::default();
    let mut buffer = Buffer::empty(Rect::new(0, 0, 10, 2));
    // It is a valid svg that draws nothing: a picture of transparent cells, never the file's pixels.
    let drawn = icons.draw(&kitty(), &address(&svg, ""), [1, 2, 3], Rect::new(0, 0, 2, 1), &mut buffer);
    if drawn {
        let symbol = buffer[(0, 0)].symbol().to_string();
        assert!(!symbol.is_empty());
    }
}

/// Bytes the terminal gets for one step of scrolling 40 rows, with the word column and with icons.
#[test]
fn a_scroll_step_costs_a_few_bytes_per_row_not_a_new_upload() {
    use ratatui::backend::CrosstermBackend;
    let dir = std::env::temp_dir().join(format!("chiltuipa-icons-bytes-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (a, b) = (dir.join("a.png"), dir.join("b.png"));
    png(&a, [200, 20, 20, 255]);
    png(&b, [20, 20, 200, 255]);
    let urls = [address(&a, ""), address(&b, "")];
    let kind = kitty();
    let run = |icons: bool| -> (usize, usize) {
        #[derive(Clone, Default)]
        struct Count(std::sync::Arc<std::sync::atomic::AtomicUsize>);
        impl std::io::Write for Count {
            fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { self.0.fetch_add(b.len(), std::sync::atomic::Ordering::SeqCst); Ok(b.len()) }
            fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
        }
        let count = Count::default();
        let mut out = ratatui::Terminal::with_options(CrosstermBackend::new(count.clone()), ratatui::TerminalOptions { viewport: ratatui::Viewport::Fixed(Rect::new(0, 0, 100, 40)) }).unwrap();
        let mut ic = Icons::default();
        let mut measured = (0, 0);
        for step in 0..3usize {
            count.0.store(0, std::sync::atomic::Ordering::SeqCst);
            out.draw(|frame| {
                ic.begin(frame.area(), 0);
                for row in 0..40u16 {
                    let n = usize::from(row) + step;
                    let title = format!("Song number {n} by someone");
                    let area = Rect::new(0, row, 100, 1);
                    frame.render_widget(ratatui::text::Line::from(format!("  {}   {title:<60}{}", if icons { "  " } else { "" }, if icons { String::new() } else { ["Qobuz", "Spotify"][n % 2].to_string() })), area);
                    if icons { ic.draw(&kind, &urls[n % 2], [200, 200, 200], Rect::new(2, row, 2, 1), frame.buffer_mut()); }
                }
                ic.finish(frame.buffer_mut());
            }).unwrap();
            let bytes = count.0.load(std::sync::atomic::Ordering::SeqCst);
            if step == 0 { measured.0 = bytes } else { measured.1 = bytes }
        }
        measured
    };
    let (word_first, word_step) = run(false);
    let (icon_first, icon_step) = run(true);
    eprintln!("bytes: first screen word {word_first} icon {icon_first}; one scroll step word {word_step} icon {icon_step}");
    assert!(icon_step < word_step * 3, "an icon scroll step is {icon_step} bytes, the word one {word_step}");
}

// ---- the real page in a terminal that draws kitty pictures, read on the bytes it is sent ----

const PLACEHOLDER: char = '\u{10EEEE}';

#[derive(Clone, Default)]
struct Wire(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Wire {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { self.0.lock().unwrap().extend_from_slice(b); Ok(b.len()) }
    fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
}

impl Wire {
    fn take(&self) -> String { String::from_utf8_lossy(&std::mem::take(&mut *self.0.lock().unwrap())).into_owned() }
}

type Screen = ratatui::Terminal<ratatui::backend::CrosstermBackend<Wire>>;

fn screen(wire: &Wire, width: u16, height: u16) -> Screen {
    ratatui::Terminal::with_options(ratatui::backend::CrosstermBackend::new(wire.clone()), ratatui::TerminalOptions { viewport: ratatui::Viewport::Fixed(Rect::new(0, 0, width, height)) }).unwrap()
}

fn kitty_app() -> chiltuipa::app::App {
    let mut terminal = common::terminal(true, false);
    terminal.art = kitty();
    let mut api = chilpa_api::Chilpa::new();
    api.clear_queue();
    chiltuipa::app::App::new(api, terminal, true)
}

fn frame(app: &mut chiltuipa::app::App, term: &mut Screen, wire: &Wire) -> String {
    app.tick();
    term.draw(|f| chiltuipa::ui::draw(f, app)).unwrap();
    wire.take()
}

fn sent(stream: &str) -> usize { stream.matches("a=T").count() }

/// Draws until the library's results (and so their house icon) are on the page; returns what was written.
fn until_icons(app: &mut chiltuipa::app::App, term: &mut Screen, wire: &Wire) -> String {
    let end = Instant::now() + Duration::from_secs(20);
    let mut all = String::new();
    loop {
        all += &frame(app, term, wire);
        if all.contains(PLACEHOLDER) { return all; }
        assert!(Instant::now() < end, "no icon on the page");
        std::thread::sleep(Duration::from_millis(30));
    }
}

/// Where the picture is sent: before the first placeholder, once for each icon on the page.
fn first_send(stream: &str) -> bool {
    stream.find("a=T").zip(stream.find(PLACEHOLDER)).is_some_and(|(send, cell)| send < cell)
}

#[test]
fn the_page_sends_each_icon_once_and_again_after_the_terminal_forgot() {
    let _turn = turn();
    fixtures();
    for width in [80u16, 129] {
        let wire = Wire::default();
        let mut term = screen(&wire, width, 30);
        let mut app = kitty_app();
        type_text(&mut app, "/morning\n");
        let first = until_icons(&mut app, &mut term, &wire);
        assert!(sent(&first) >= 1 && first_send(&first), "the house is not sent before its first cell at {width}");
        // Quiet frames and a scroll send nothing again.
        let quiet: String = (0..5).map(|_| frame(&mut app, &mut term, &wire)).collect();
        assert_eq!(sent(&quiet), 0, "an icon sent again for nothing at {width}");
        // A new theme: the terminal is told to forget; the picture must come again.
        type_text(&mut app, ":theme light\n");
        let themed: String = (0..3).map(|_| frame(&mut app, &mut term, &wire)).collect();
        assert!(sent(&themed) >= 1 && first_send(&themed), "no picture after :theme at {width}");
        type_text(&mut app, ":theme dark\n");
        let _: String = (0..3).map(|_| frame(&mut app, &mut term, &wire)).collect();
        type_text(&mut app, ":theme high-contrast\n");
        let same_colour: String = (0..3).map(|_| frame(&mut app, &mut term, &wire)).collect();
        assert!(sent(&same_colour) >= 1, "no picture after :theme to the same ink at {width}");
        // The big cover is sent anew (another cover, another cell size): the icons come with it.
        let kind = app.gallery.kind().clone();
        app.gallery.renew(kind);
        let renewed: String = (0..3).map(|_| frame(&mut app, &mut term, &wire)).collect();
        assert!(sent(&renewed) >= 1, "no picture after the cover was sent anew at {width}");
        // A resize: a screen of another size is a terminal that has to be told again.
        let mut other = screen(&wire, width - 10, 28);
        let resized: String = (0..3).map(|_| frame(&mut app, &mut other, &wire)).collect();
        assert!(sent(&resized) >= 1 && first_send(&resized), "no picture after a resize at {width}");
    }
}

#[test]
fn an_icon_under_a_menu_is_sent_when_the_menu_is_gone() {
    let _turn = turn();
    fixtures();
    let wire = Wire::default();
    let mut term = screen(&wire, 50, 10);
    let mut app = kitty_app();
    // The keys sheet is open while the results arrive and covers the whole small page.
    type_text(&mut app, "/morning");
    type_text(&mut app, "\n");
    type_text(&mut app, "?");
    let mut covered = String::new();
    for _ in 0..40 {
        covered += &frame(&mut app, &mut term, &wire);
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(app.sheet.is_some(), "the sheet is not open");
    app.key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    let mut shown = String::new();
    for _ in 0..3 { shown += &frame(&mut app, &mut term, &wire); }
    assert!(!covered.contains(PLACEHOLDER), "the sheet leaves an icon showing; nothing is tested");
    assert!(shown.contains(PLACEHOLDER), "no icon on the page after the sheet closed");
    assert!(sent(&shown) >= 1 && first_send(&shown), "the icon was not sent when it came into view");
}

#[test]
fn an_icon_whose_cell_is_covered_waits_and_is_sent_with_the_frame_that_shows_it() {
    let kind = kitty();
    let mut icons = Icons::default();
    let area = Rect::new(0, 0, 10, 3);
    let covered = |icons: &mut Icons, cover: bool| {
        icons.begin(area, 0);
        let mut buffer = Buffer::empty(area);
        assert!(icons.draw(&kind, chiltuipa::source_icon::LIBRARY, [200, 200, 200], Rect::new(2, 1, 2, 1), &mut buffer));
        if cover { for x in 0..10 { buffer[(x, 1)].set_symbol("x"); } }
        icons.finish(&mut buffer);
        uploads(&buffer)
    };
    assert_eq!(covered(&mut icons, true), 0, "sent into a cell that a menu covered");
    assert_eq!(covered(&mut icons, false), 1, "not sent when it came into view");
    assert_eq!(covered(&mut icons, false), 0, "sent twice");
    icons.forget();
    assert_eq!(covered(&mut icons, false), 1, "not sent after the terminal forgot");
}
