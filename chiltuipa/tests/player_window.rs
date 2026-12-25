//! The window as a client of the player: it never plays or queues by its own facade, and what the
//! player sends is drawn without control characters. Real host and facade (temporary profile,
//! generated WAV files, the file output: no sound), and a scripted player for what a real one
//! does not send.

mod common;

use chilpa_api::Chilpa;
use chilpa_remote::state::Mode;
use chilpa_remote::unix::{HoldsProfileLock, Listener, Policy, SocketPaths};
use chilpa_remote::*;
use chiltuipa::app::{App, Playback};
use chiltuipa::player::client::RemotePlayer;
use chiltuipa::player::FacadeEngine;
use chilpa_tui_player::{Config, Host};
use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

struct Lock;
impl HoldsProfileLock for Lock {}

struct Runtime(PathBuf);

impl Runtime {
    fn new() -> Runtime {
        static N: AtomicUsize = AtomicUsize::new(0);
        let p = std::env::temp_dir().join(format!("pw-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&p).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o700)).unwrap();
        Runtime(p)
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Rig {
    host: Option<Host>,
    paths: SocketPaths,
    _runtime: Runtime,
}

impl Rig {
    fn start() -> Rig {
        Rig::start_with_build("test")
    }

    fn start_with_build(build: &str) -> Rig {
        let runtime = Runtime::new();
        let paths = SocketPaths::new(Some(&runtime.0), "test").unwrap();
        let listener = Listener::bind(&paths, Policy::current(), Lock).unwrap();
        let host = Host::start(listener, || {
            let mut api = Chilpa::new();
            api.use_output("file:capture", false);
            FacadeEngine::new(api)
        }, Config::new(build, 9)).unwrap();
        Rig { host: Some(host), paths, _runtime: runtime }
    }

    fn client(&self) -> RemotePlayer {
        RemotePlayer::connect(&self.paths, "test", Duration::from_secs(10)).expect("connect")
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        if let Some(h) = self.host.take() {
            h.handle().shutdown(false);
            let _ = h.wait();
        }
    }
}

fn window(player: RemotePlayer) -> App {
    let mut api = Chilpa::new();
    api.use_output("file:capture", false);
    api.clear_queue();
    let mut app = App::with_playback(api, common::terminal(false, false), true, Playback::remote(player));
    common::settle(&mut app, 80, 24);
    app
}

fn wait_for(what: &str, mut ok: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !ok() {
        assert!(Instant::now() < end, "never: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The window's own facade has made no sound and holds no queue.
fn silent(app: &App, what: &str) {
    assert!(!app.api.now_playing().playing, "the window's own facade plays after {what}");
    assert!(app.api.queue_paths().is_empty(), "the window's own facade queued after {what}: {:?}", app.api.queue_paths());
}

const ACTIONS: &[&str] = &[
    "playback.play", "playback.pause", "playback.toggle", "playback.seek", "playback.volume", "playback.volumeUp",
    "playback.volumeDown", "playback.mute", "playback.sleep", "playback.next", "playback.prev", "playback.shuffle",
    "playback.repeat", "playback.seekForward", "playback.seekBack", "focus.seekForwardLong", "queue.next", "queue.previous",
    "ui.queue", "ui.escape", "settings.set",
];
const STEPS: &[&str] = &["down", "play", "queue", "up", "menu", "first", "last", "favorite", "halfDown", "pageUp"];

#[test]
fn a_window_in_remote_mode_never_plays_or_queues_by_its_own_facade() {
    let _turn = common::turn();
    let rig = Rig::start();
    let watcher = rig.client();
    let mut app = window(rig.client());
    silent(&app, "opening");
    // Enter on a record opens it, Enter on a song plays it: the part that would make sound.
    app.run("list.play", &Value::Null);
    common::settle(&mut app, 80, 24);
    app.run("list.play", &Value::Null);
    silent(&app, "enter on a song");
    app.run("list.queue", &Value::Null);
    silent(&app, "queue a song");
    for action in ACTIONS {
        for args in [Value::Null, json!({"argument": "5", "value": 10, "relative": true}), json!({"argument": "clear"}), json!({"argument": "save x"})] {
            app.run(action, &args);
            silent(&app, action);
        }
    }
    for key in ["audio.device", "audio.backend", "audio.exclusive", "playback.gapless", "playback.keepQueue", "playback.normalize"] {
        app.run("settings.set", &json!({"key": key, "argument": "true"}));
        silent(&app, key);
        assert!(!app.notice.contains("Not yet"), "{key}: {}", app.notice);
    }
    // Every list step on the albums, an album's songs, the queue and the menu of each row.
    for page in 0..3 {
        for step in STEPS {
            app.run(&format!("list.{step}"), &Value::Null);
            silent(&app, step);
            common::settle(&mut app, 80, 24);
            if app.menu.is_some() {
                for entry in 0..4 {
                    app.run("list.down", &Value::Null);
                    app.run("list.play", &Value::Null);
                    silent(&app, &format!("menu entry {entry}"));
                    app.run("list.menu", &Value::Null);
                }
                app.menu = None;
            }
        }
        if page == 1 {
            app.run("ui.queue", &Value::Null);
        }
    }
    // The player did play, which proves the commands arrived and the checks above mean something.
    wait_for("the player plays", || watcher.model().transport.mode == Mode::Playing || !watcher.model().queue.is_empty());
    silent(&app, "the end");
}

#[test]
fn enter_on_a_song_plays_the_album_in_the_player() {
    let _turn = common::turn();
    let rig = Rig::start();
    let watcher = rig.client();
    let mut app = window(rig.client());
    app.run("list.play", &Value::Null);
    common::settle(&mut app, 80, 24);
    app.run("list.play", &Value::Null);
    let m = {
        wait_for("playing", || watcher.model().transport.mode == Mode::Playing);
        watcher.model()
    };
    assert!(m.queue.len() >= 2, "the album is the queue: {}", m.queue.len());
    assert!(m.queue.iter().all(|q| q.track < chilpa_remote::state::INTERNED_FROM), "library tracks go by their number");
    silent(&app, "enter");
    wait_for("shown", || {
        app.tick();
        app.now.playing && app.now.count == m.queue.len() && !app.now.title.is_empty()
    });
    // The queue page: rows by item id, and an entry's menu removes and moves in the player.
    app.run("ui.queue", &Value::Null);
    common::settle(&mut app, 80, 24);
    let first = watcher.model().queue[1].id.0;
    let before = watcher.model().queue.len();
    app.run("list.first", &Value::Null);
    app.run("list.down", &Value::Null);
    app.run("list.menu", &Value::Null);
    let acts: Vec<String> = app.menu.as_ref().unwrap().entries.iter().map(|(a, _)| a.clone()).collect();
    assert_eq!(acts, ["listen:play", "listen:remove", "listen:up", "listen:down", "info"]);
    app.run("list.down", &Value::Null);
    app.run("list.play", &Value::Null);
    std::thread::sleep(Duration::from_secs(1));
    app.tick();
    wait_for("removed", || watcher.model().queue.len() == before - 1);
    assert!(watcher.model().queue.iter().all(|q| q.id.0 != first));
    silent(&app, "the queue page");
}

// The scripted player.

struct Script {
    _runtime: Runtime,
    listener: Listener,
}

impl Script {
    fn join(title: &str) -> (Script, App, UnixStream) {
        let runtime = Runtime::new();
        let paths = SocketPaths::new(Some(&runtime.0), "test").unwrap();
        let listener = Listener::bind(&paths, Policy::current(), Lock).unwrap();
        let script = Script { _runtime: runtime, listener };
        let c = std::thread::spawn(move || RemotePlayer::connect(&paths, "test", Duration::from_secs(10)));
        let mut s = script.listener.accept().unwrap();
        s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        assert!(matches!(read_frame(&mut s).unwrap(), Some(Message::Hello { .. })));
        write_frame(&mut s, &Message::Welcome { protocol: CURRENT, build: "t".into(), player_run: 1 }).unwrap();
        assert!(matches!(read_frame(&mut s).unwrap(), Some(Message::Subscribe { .. })));
        let item = QueueItem { id: 1, track: (1u64 << 63).to_string(), title: title.into(), artist: format!("{title}!"), album: title.into(), duration_ms: Some(200_000) };
        let transport = Transport { playing: true, paused: false, position_ms: 1_000, rate_milli: 1000 };
        write_frame(&mut s, &Message::SnapshotBegin { seq: 0, now_playing: Some(item.clone()), transport, volume: 50, outputs: vec![], library_rev: 1, queue_len: 1, current: Some(1), shuffle: false, repeat: RepeatMode::Off, sound: Default::default() }).unwrap();
        write_frame(&mut s, &Message::QueueChunk { items: vec![item] }).unwrap();
        write_frame(&mut s, &Message::SnapshotEnd).unwrap();
        let app = window(c.join().unwrap().expect("connected"));
        (script, app, s)
    }
}

#[test]
fn a_title_with_an_escape_is_taken_out_everywhere_it_is_drawn() {
    let _turn = common::turn();
    let (_script, mut app, _s) = Script::join("Evil\u{1b}]0;owned\u{7}\u{9b}31m song");
    app.tick();
    assert_eq!(app.now.title, "Evil]0;owned31m song");
    assert!(!app.now.artist.chars().any(char::is_control) && !app.now.album.chars().any(char::is_control));
    app.run("ui.queue", &Value::Null);
    let screen = common::settle(&mut app, 100, 24);
    assert!(screen.contains("Evil"), "{screen}");
    assert!(!screen.chars().any(|c| c.is_control() && c != '\n'), "a control character was drawn");
    silent(&app, "reading");
}

#[test]
fn a_lost_player_says_so_and_the_keys_do_nothing_else() {
    let _turn = common::turn();
    let (_script, mut app, s) = Script::join("Song");
    drop(s);
    wait_for("lost", || {
        app.tick();
        app.notice.contains("The player has stopped")
    });
    assert!(!app.now.playing);
    for action in ["playback.toggle", "playback.next", "list.play"] {
        app.notice.clear();
        app.run(action, &Value::Null);
        silent(&app, action);
    }
    app.notice.clear();
    app.run("playback.toggle", &Value::Null);
    assert!(app.notice.contains("The player has stopped"), "{}", app.notice);
}

#[test]
fn the_window_shows_the_players_sound_and_mute_and_the_output_go_to_the_player() {
    let _turn = common::turn();
    let rig = Rig::start();
    let watcher = rig.client();
    let mut app = window(rig.client());
    app.run("list.play", &Value::Null);
    common::settle(&mut app, 80, 24);
    app.run("list.play", &Value::Null);
    // What the player says about its sound is what the window shows: source, device and the verdict of the path.
    wait_for("the sound line", || {
        app.tick();
        let sound = watcher.model().sound.clone();
        !sound.source.is_empty() && app.now.source == sound.source && !app.verdict.status.is_empty() && app.verdict.status == sound.status
    });
    assert!(!(app.device.0.is_empty() && app.device.1.is_empty()), "no device line");
    silent(&app, "the sound line");
    // Mute is the player's: the window's own facade stays out, and the mark comes back from the player.
    assert!(!app.volume.muted);
    app.set_muted(true);
    wait_for("muted in the player", || watcher.model().sound.muted);
    wait_for("muted in the window", || {
        app.tick();
        app.volume.muted
    });
    app.set_muted(false);
    wait_for("not muted", || !watcher.model().sound.muted);
    // A setting of the output goes to the player and leaves the window silent.
    app.run("settings.set", &json!({"key": "audio.device", "argument": "no-such-output"}));
    silent(&app, "an output");
}

#[test]
fn a_player_of_another_build_is_joined_and_the_window_says_so_and_names_restart() {
    let runtime = Runtime::new();
    let paths = SocketPaths::new(Some(&runtime.0), "test").unwrap();
    let listener = Listener::bind(&paths, Policy::current(), Lock).unwrap();
    let host = Host::start(listener, || {
        let mut api = Chilpa::new();
        api.use_output("file:capture", false);
        FacadeEngine::new(api)
    }, Config::new("0.0.1-older", 9)).unwrap();
    let app = window(RemotePlayer::connect(&paths, "test", Duration::from_secs(10)).expect("connect"));
    let words = app.connected_words();
    assert!(words.contains("0.0.1-older") && words.contains(":restart"), "{words}");
    host.handle().shutdown(false);
    let _ = host.wait();
    // The same build gets the ordinary words.
    let rig = Rig::start_with_build(&chiltuipa::player::identity().0);
    let app = window(rig.client());
    assert_eq!(app.connected_words(), chilpa_i18n::t(chiltuipa::player::start::CONNECTED));
}

/// The favorite key in a window marks the song that plays in the player, in the library, and says so.
#[test]
fn the_favorite_key_marks_the_song_the_player_plays() {
    let _turn = common::turn();
    let rig = Rig::start();
    let watcher = rig.client();
    let mut app = window(rig.client());
    app.run("list.play", &Value::Null);
    common::settle(&mut app, 80, 24);
    app.run("list.play", &Value::Null);
    wait_for("shown", || {
        app.tick();
        app.now.playing && !app.now.title.is_empty() && watcher.model().current.is_some()
    });
    let id = app.playing_id("").expect("the library id of the song");
    let favorite = |app: &mut App| app.api.marks().expect("marks").favorite("track", &id.to_string());
    assert!(!favorite(&mut app));
    app.run("playback.favorite", &Value::Null);
    assert!(app.notice.starts_with("Favorite: "), "{}", app.notice);
    assert!(favorite(&mut app), "the library does not hold the favorite");
    app.run("playback.favorite", &Value::Null);
    assert!(app.notice.starts_with("Not a favorite: "), "{}", app.notice);
    assert!(!favorite(&mut app), "the favorite is still there");
    silent(&app, "the favorite key");
}
