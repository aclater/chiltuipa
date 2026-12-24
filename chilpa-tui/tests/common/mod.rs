//! A profile and a small library of its own, made once for each test program.
#![allow(dead_code)]

use chilpa_api::Chilpa;
use chilpa_tui::app::App;
use chilpa_tui::art::Kind;
use chilpa_tui::cells::{Depth, Shapes};
use chilpa_tui::term::Terminal;
use ratatui::backend::TestBackend;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

/// The facade reads its profile from the environment, so one test at a time.
pub fn turn() -> MutexGuard<'static, PathBuf> {
    static PROFILE: OnceLock<Mutex<PathBuf>> = OnceLock::new();
    PROFILE.get_or_init(|| {
        let root = std::env::temp_dir().join(format!("chilpa-tui-test-{}-{}", std::process::id(), env!("CARGO_CRATE_NAME")));
        let _ = std::fs::remove_dir_all(&root);
        for (name, folder) in [("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "data"), ("XDG_CACHE_HOME", "cache")] {
            std::env::set_var(name, root.join(folder));
        }
        std::env::set_var("CHILPA_DEV", "1");
        std::env::set_var("CHILPA_CAPTURE_REALTIME", "1");
        std::env::set_var("DBUS_SESSION_BUS_ADDRESS", "unix:path=/dev/null");
        library(&root.join("music"));
        let mut api = Chilpa::new();
        assert!(api.start_scan(&root.join("music")), "{}", api.now_playing().error);
        while api.scan_status().running {
            api.poll();
            std::thread::sleep(Duration::from_millis(10));
        }
        api.use_output("file:capture", false);
        Mutex::new(root)
    }).lock().unwrap_or_else(|e| e.into_inner())
}

/// Two records by two artists: 30 s of quiet tone a track, WAV with ID3.
pub fn library(root: &Path) {
    for (artist, album, year, tracks, cover) in [
        ("Anna Bell", "Morning Field", "2020", ["Dew", "Gate", "Lark"], [200, 60, 40]),
        ("夜の庭園", "Stones", "2023", ["Moss", "Lantern", "Rain"], [40, 80, 200]),
    ] {
        let folder = root.join(artist).join(album);
        std::fs::create_dir_all(&folder).unwrap();
        image::RgbImage::from_fn(300, 300, |x, y| image::Rgb(if (x / 50 + y / 50) % 2 == 0 { cover } else { [240, 230, 210] })).save(folder.join("cover.png")).unwrap();
        for (n, title) in tracks.iter().enumerate() {
            let number = (n + 1).to_string();
            wav(&folder.join(format!("{number} {title}.wav")), 30, &[("TIT2", title), ("TPE1", artist), ("TPE2", artist), ("TALB", album), ("TYER", year), ("TRCK", &number)]);
        }
    }
}

fn wav(path: &Path, seconds: u32, tags: &[(&str, &str)]) {
    let rate = 44_100u32;
    let mut sound = Vec::new();
    for i in 0..rate * seconds {
        let v = ((f64::from(i) * 440.0 / f64::from(rate) * std::f64::consts::TAU).sin() * 3000.0) as i16;
        sound.extend(v.to_le_bytes());
        sound.extend(v.to_le_bytes());
    }
    let mut frames = Vec::new();
    for (id, text) in tags {
        let mut body = vec![1u8, 0xff, 0xfe];
        body.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        frames.extend(id.as_bytes());
        frames.extend((body.len() as u32).to_be_bytes());
        frames.extend([0, 0]);
        frames.extend(body);
    }
    let size = frames.len() as u32;
    let mut id3 = b"ID3\x03\x00\x00".to_vec();
    id3.extend([21, 14, 7, 0].map(|by| (size >> by & 0x7f) as u8));
    id3.extend(frames);
    if id3.len() % 2 == 1 { id3.push(0); }
    let mut file = Vec::new();
    let mut chunk = |name: &[u8], body: &[u8]| {
        file.extend(name);
        file.extend((body.len() as u32).to_le_bytes());
        file.extend(body);
    };
    let mut format = Vec::new();
    format.extend(1u16.to_le_bytes());
    format.extend(2u16.to_le_bytes());
    format.extend(rate.to_le_bytes());
    format.extend((rate * 4).to_le_bytes());
    format.extend(4u16.to_le_bytes());
    format.extend(16u16.to_le_bytes());
    chunk(b"fmt ", &format);
    chunk(b"data", &sound);
    chunk(b"id3 ", &id3);
    let mut out = b"RIFF".to_vec();
    out.extend((file.len() as u32 + 4).to_le_bytes());
    out.extend(b"WAVE");
    out.extend(file);
    std::fs::write(path, out).unwrap();
}

pub fn terminal(color: bool, art: bool) -> Terminal {
    let art = if art { Kind::Cells { shapes: Shapes::Octants, depth: Depth::True, cell: (10, 20) } } else { Kind::Off };
    Terminal { name: "test".into(), tmux: false, colors: color.then_some(Depth::True), dark: true, art }
}

pub fn app(color: bool, art: bool) -> App {
    let mut api = Chilpa::new();
    // The queue of the test before is kept, as it should be.
    api.clear_queue();
    let mut app = App::new(api, terminal(color, art), true);
    settle(&mut app, 80, 24);
    app
}

/// Draws until nothing is on its way, and gives the screen as text.
pub fn settle(app: &mut App, width: u16, height: u16) -> String {
    let mut screen = ratatui::Terminal::new(TestBackend::new(width, height)).unwrap();
    let until = Instant::now() + Duration::from_secs(20);
    loop {
        app.tick();
        screen.draw(|frame| chilpa_tui::ui::draw(frame, app)).unwrap();
        if !app.busy() { break; }
        assert!(Instant::now() < until, "still busy");
        std::thread::sleep(Duration::from_millis(10));
    }
    text(screen.backend())
}

pub fn text(backend: &TestBackend) -> String {
    let buffer = backend.buffer();
    let mut out = String::new();
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            out.push_str(buffer[(x, y)].symbol());
        }
        out.push('\n');
    }
    out
}

/// Runs until `done`, as the window's loop does.
pub fn wait(app: &mut App, what: &str, done: impl Fn(&App) -> bool) {
    let until = Instant::now() + Duration::from_secs(20);
    while !done(app) {
        app.tick();
        assert!(Instant::now() < until, "never: {what}; {:?}", app.now);
        std::thread::sleep(Duration::from_millis(20));
    }
}
