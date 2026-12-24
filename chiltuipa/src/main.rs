//! `chiltuipa`: Chilpa in a terminal.

use chilpa_api::Chilpa;
use chiltuipa::app::App;
use chiltuipa::{term, ui};
use crossterm::event::{self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyEventKind, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen};
use crossterm::execute;
use std::io::{stdin, stdout, IsTerminal, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const HELP: &str = "Chilpa in a terminal.

  --add FOLDER    add a folder to the library and read it
  --output ID     play to this output from now on
  --outputs       list the outputs and leave
  --art HOW       auto, kitty, iterm, sixel, cells or off
  --upgrade-library  upgrade an older Chilpa library (asks first), then end: start chiltuipa again
  --keep-playing  the music goes on when the window closes (experimental)
  --probe         say what the terminal can show and leave
  --log FILE      where Chilpa's messages go
  player          run the music without a window (experimental)
  player --stop   end the music that plays in the background

In the window, ? shows the keys and : opens the command line.";

/// How often the facade is asked what happened: the desktop's own tick.
const TICK: Duration = Duration::from_millis(250);
/// The same while a cover or a page is on its way.
const SOON: Duration = Duration::from_millis(20);

/// When a picture sent through tmux has arrived.
const SETTLED: Duration = Duration::from_millis(300);

static LEAVE: AtomicBool = AtomicBool::new(false);
/// This window is a client of the player: it never drops its facade.
static CLIENT: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct Options {
    add: Vec<PathBuf>,
    output: Option<String>,
    outputs: bool,
    art: term::Wanted,
    probe: bool,
    upgrade_library: bool,
    keep_playing: bool,
    #[cfg_attr(not(unix), allow(dead_code))]
    log: Option<PathBuf>,
}

fn options() -> Result<Options, String> {
    let mut found = Options::default();
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{} needs a value", arg.to_string_lossy()));
        match arg.to_str() {
            Some("--add") => found.add.push(value()?.into()),
            Some("--output") => found.output = Some(value()?.to_string_lossy().into_owned()),
            Some("--outputs") => found.outputs = true,
            Some("--art") => found.art = value()?.to_str().and_then(term::Wanted::named).ok_or("--art takes auto, kitty, iterm, sixel, cells or off")?,
            Some("--probe") => found.probe = true,
            Some("--upgrade-library") => found.upgrade_library = true,
            Some("--keep-playing") => found.keep_playing = true,
            Some("--log") => found.log = Some(value()?.into()),
            Some("--help" | "-h") => { println!("{HELP}"); std::process::exit(0) }
            Some("--version") => { println!("chiltuipa {} ({})", env!("CHILTUIPA_VERSION"), env!("CHILTUIPA_COMMIT")); std::process::exit(0) }
            _ => return Err(format!("unknown option {}\n\n{HELP}", arg.to_string_lossy())),
        }
    }
    Ok(found)
}

fn main() {
    let started = Instant::now();
    if std::env::args_os().nth(1).is_some_and(|a| a == "player") && std::env::args_os().nth(2).is_some_and(|a| a == "--stop") {
        stop_player();
    }
    if std::env::args_os().nth(1).is_some_and(|a| a == "player") {
        chiltuipa::player::process::main();
    }
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    chilpa_api::heap_arenas::cap();
    let options = options().unwrap_or_else(|why| {
        eprintln!("{why}");
        std::process::exit(2);
    });
    if options.probe {
        let _ = enable_raw_mode();
        let terminal = term::probe(options.art);
        let every_key = crossterm::terminal::supports_keyboard_enhancement().unwrap_or(false);
        let _ = disable_raw_mode();
        println!("{} every_key={every_key}", terminal.said());
        return;
    }
    if !options.outputs && !(stdin().is_terminal() && stdout().is_terminal()) {
        eprintln!("chiltuipa needs a terminal");
        std::process::exit(2);
    }
    // The facade and what it is built on write to stderr, which is the screen.
    // Refused with exit code 1 when it cannot be opened safely (see docs/guide.md).
    #[cfg(unix)]
    {
        let own_folder = options.log.is_none();
        let Some(log) = options.log.clone().or_else(chiltuipa::log::default_from_env) else {
            eprintln!("chiltuipa: no private folder for the log; name one with --log FILE");
            std::process::exit(1);
        };
        if let Err(why) = stderr_to(&log, own_folder) {
            eprintln!("chiltuipa: {} cannot be written: {why}", log.to_string_lossy().escape_debug());
            std::process::exit(1);
        }
    }
    let keep = (options.keep_playing || chiltuipa::config::Config::load().background_player) && !options.upgrade_library && !options.outputs;
    if keep && options.output.is_some() {
        println!("chiltuipa: --output is not used with --keep-playing: the player plays to the output set in chiltuipa without --keep-playing.");
        std::process::exit(2);
    }
    // Chilpa itself may be open, in a window or in the tray: it is not asked
    // for anything. Two of these programs on one profile are one too many, so
    // the profile is locked first. With the player in the background, the player holds it
    // and this process is a window of it.
    let mut remote = None;
    let _only = if keep {
        remote = Some(background().unwrap_or_else(|text| {
            println!("{text}");
            std::process::exit(1);
        }));
        None
    } else {
        match chiltuipa::overlay::enter() {
            Ok(lock) => Some(lock),
            Err(why) => {
                let said = if why == chiltuipa::overlay::ALREADY_RUNNING && chiltuipa::player::start::paths().is_ok_and(|p| chiltuipa::player::start::player_runs(&p)) {
                    chiltuipa::player::start::IN_BACKGROUND.to_string()
                } else {
                    why
                };
                println!("{said}");
                std::process::exit(1);
            }
        }
    };
    // Chilpa's library is looked at before anything opens it, and is never
    // upgraded from here unless that was asked for. (A window of the player did it before it started one.)
    let upgrading = if keep {
        false
    } else {
        match chiltuipa::overlay::check_library(options.upgrade_library) {
            Ok(upgrading) => upgrading,
            Err(text) => {
                println!("{text}");
                std::process::exit(1);
            }
        }
    };
    chilpa_api::startup_chain::arm();
    let mut api = Chilpa::new();
    if options.outputs {
        let until = Instant::now() + Duration::from_secs(5);
        while !api.outputs_listed() && Instant::now() < until {
            std::thread::sleep(SOON);
        }
        for output in api.outputs() {
            println!("{}\t{}\t{}{}", output.id, output.label, output.detail, if output.bit_perfect { "\tbit-perfect" } else { "" });
        }
        chilpa_api::startup_chain::mark_healthy();
        return;
    }
    if upgrading {
        upgrade_and_leave(api);
    }
    // Not start_services: it also starts Chilpa's own media controls, which call themselves Chilpa.
    // The library is current here (the gate above); each of these returns at once while the facade says the library is upgrading.
    api.start_plugins();
    if remote.is_none() {
        api.start_scrobbling();
    }
    api.start_servers();
    if let Some(output) = &options.output {
        api.use_output(output, false);
    }
    if let Err(why) = window(api, remote, &options, started) {
        let _ = writeln!(stdout(), "chiltuipa: {why}");
        std::process::exit(1);
    }
}

fn window(api: Chilpa, remote: Option<chiltuipa::player::RemotePlayer>, options: &Options, started: Instant) -> std::io::Result<()> {
    on_signals();
    enable_raw_mode()?;
    let restore = Restore;
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        put_back();
        hook(panic);
        if CLIENT.load(Ordering::Relaxed) {
            // A window of the player never drops its facade: that would write a session.
            std::process::exit(101);
        }
    }));
    let terminal = term::probe(options.art);
    let every_key = crossterm::terminal::supports_keyboard_enhancement().unwrap_or(false);
    eprintln!("chiltuipa: {} every_key={every_key}", terminal.said());
    execute!(stdout(), EnterAlternateScreen, EnableBracketedPaste)?;
    if every_key {
        execute!(stdout(), PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES))?;
    }
    let mut screen = ratatui::Terminal::new(ratatui::backend::CrosstermBackend::new(stdout()))?;
    let client = remote.is_some();
    CLIENT.store(client, Ordering::Relaxed);
    let mut app = match remote {
        Some(player) => App::with_playback(api, terminal, every_key, chiltuipa::app::Playback::remote(player)),
        None => App::new(api, terminal, every_key),
    };
    let mut media = chiltuipa::media::start();
    let mut drawn = Vec::new();
    let mut draw = true;
    let mut first = true;
    let mut again = None;
    let mut adding: std::collections::VecDeque<PathBuf> = options.add.iter().cloned().collect();
    let looped = (|| -> std::io::Result<()> {
        while !app.quit && !LEAVE.load(Ordering::Relaxed) {
            if draw {
                screen.draw(|frame| ui::draw(frame, &mut app))?;
                // A sixel or iTerm2 picture lies over the text and blanks do not
                // take it away, so a page with other pictures starts clean.
                if app.gallery.kind().lingers() && app.drawn != drawn {
                    if !drawn.is_empty() {
                        screen.clear()?;
                        screen.draw(|frame| ui::draw(frame, &mut app))?;
                    }
                    drawn.clone_from(&app.drawn);
                }
                // tmux may pass a picture on after the cells that show it, and
                // kitty looks for one only when it draws a cell.
                if app.gallery.kind().overtaken() && app.drawn != drawn {
                    drawn.clone_from(&app.drawn);
                    again = Some(Instant::now() + SETTLED);
                }
                if first {
                    first = false;
                    chilpa_api::startup_chain::mark_healthy();
                    eprintln!("chiltuipa: first frame after {} ms", started.elapsed().as_millis());
                }
            }
            if again.is_some_and(|at| Instant::now() >= at) {
                again = None;
                term::refresh_tmux();
            }
            draw = false;
            let mut size_changed = false;
            let wait = if app.busy() { SOON } else { TICK };
            // Every key that is waiting is taken before anything is drawn.
            // Waited for here and not in crossterm, which reads a terminal that
            // went away for ever.
            if !keys_within(wait) {
                break;
            }
            while event::poll(Duration::ZERO)? {
                draw = true;
                match event::read()? {
                    Event::Key(key) if key.kind != KeyEventKind::Release => app.key(key),
                    Event::Paste(text) => app.paste(&text),
                    Event::Resize(..) => size_changed = true,
                    _ => {}
                }
                if app.quit {
                    break;
                }
            }
            if size_changed {
                resized(&mut app, options);
            }
            draw |= app.tick();
            if let Some(media) = media.as_mut() {
                media.sync(&mut app);
            }
            draw |= chiltuipa::adding::next(&mut app.api, &mut adding);
        }
    Ok(())
    })();
    if client {
        return leave_client(app, restore, looped);
    }
    looped?;
    let _ = write!(stdout(), "{}", app.gallery.kind().farewell());
    let _ = stdout().flush();
    drop(restore);
    // Closing waits for the player and the card; past three seconds the
    // process leaves anyway, as the desktop does.
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(3));
        std::process::exit(0);
    });
    drop(app);
    Ok(())
}

/// Waits for the terminal to say something. False when it is gone.
#[cfg(unix)]
fn keys_within(wait: Duration) -> bool {
    let mut keys = libc::pollfd { fd: 0, events: libc::POLLIN, revents: 0 };
    // SAFETY: one pollfd, alive for the call. A signal ends the wait early.
    let ready = unsafe { libc::poll(&mut keys, 1, wait.as_millis() as i32) };
    ready <= 0 || keys.revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL) == 0
}

#[cfg(not(unix))]
fn keys_within(wait: Duration) -> bool {
    let _ = event::poll(wait);
    true
}

/// Another font size, or another screen: the covers are made for its pixels.
fn resized(app: &mut App, options: &Options) {
    let known = app.gallery.kind().cell();
    let now = match crossterm::terminal::window_size() {
        Ok(size) if size.width > 0 && size.columns > 0 && size.rows > 0 => (size.width / size.columns, size.height / size.rows),
        // Some terminals leave the pixels out, and have to be asked.
        _ => term::cell().unwrap_or(known),
    };
    // The window's padding is in some terminals' pixels: one off is the same.
    if now.0.abs_diff(known.0) > 1 || now.1.abs_diff(known.1) > 1 {
        app.terminal = term::probe(options.art);
        app.gallery.renew(app.terminal.art.clone());
    }
}

/// Puts the terminal back however the window ends.
struct Restore;

impl Drop for Restore {
    fn drop(&mut self) {
        put_back();
    }
}

fn put_back() {
    let _ = execute!(stdout(), PopKeyboardEnhancementFlags, DisableBracketedPaste, LeaveAlternateScreen, crossterm::cursor::Show);
    let _ = disable_raw_mode();
}

#[cfg(unix)]
fn stderr_to(path: &std::path::Path, own_folder: bool) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;
    let file = chiltuipa::log::open(path, own_folder)?;
    // SAFETY: both descriptors are open; stderr is replaced, not closed.
    if unsafe { libc::dup2(file.as_raw_fd(), 2) } < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

/// A closed terminal or a stop from outside ends the window in order: the
/// queue is written down and the card given back.
#[cfg(unix)]
fn on_signals() {
    extern "C" fn leave(_: libc::c_int) {
        LEAVE.store(true, Ordering::Relaxed);
    }
    for signal in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] {
        // SAFETY: the handler only stores a flag.
        unsafe { libc::signal(signal, leave as *const () as libc::sighandler_t) };
    }
}

#[cfg(not(unix))]
fn on_signals() {}

/// The one run that upgrades an older library. The facade starts the upgrade only through
/// `start_services`, and at the end of an upgrade it starts its own media controls, under the name
/// Chilpa. So this run does the upgrade and leaves; the next start is a normal one.
fn upgrade_and_leave(mut api: Chilpa) -> ! {
    api.start_services();
    loop {
        let view: serde_json::Value = serde_json::from_str(&api.library_upgrade_view()).unwrap_or_default();
        if view["failed"] == true {
            println!("chiltuipa: the library upgrade failed: {}", view["message"].as_str().unwrap_or_default());
            std::process::exit(1);
        }
        if view["active"] != true {
            break;
        }
        std::thread::sleep(SOON);
    }
    chilpa_api::startup_chain::mark_healthy();
    println!("chiltuipa: the library is upgraded. Start chiltuipa again.");
    std::process::exit(0);
}

/// The window of a player: the library gate first (before this window's own facade opens the
/// library), then the player is found or started, then the window's own profile is made.
fn background() -> Result<chiltuipa::player::RemotePlayer, String> {
    use chiltuipa::player::start::{paths, sentence, start, Limits, Outcome};
    chiltuipa::overlay::check_library(false)?;
    let exe = std::env::current_exe().map_err(|why| format!("chiltuipa: {why}"))?;
    match start(&paths()?, &exe, &[], env!("CHILTUIPA_VERSION"), Limits::DEFAULT) {
        Outcome::Player(player) => {
            chiltuipa::overlay::enter_window()?;
            Ok(player)
        }
        other => Err(sentence(other)),
    }
}

/// The end of a window that is a client: the screen is given back, one line says that the music
/// goes on, and the program leaves without dropping its facade. `:qa` ends the player first.
fn leave_client(app: App, restore: Restore, looped: std::io::Result<()>) -> std::io::Result<()> {
    let ending = app.quit_player && app.end_player();
    let playing = app.remote_playing();
    let _ = write!(stdout(), "{}", app.gallery.kind().farewell());
    let _ = stdout().flush();
    drop(restore);
    let mut code = 0;
    if let Err(why) = looped {
        let _ = writeln!(stdout(), "chiltuipa: {why}");
        code = 1;
    }
    if ending {
        let gone = chiltuipa::player::start::paths().is_ok_and(|p| chiltuipa::player::start::wait_gone(&p, Duration::from_secs(5)));
        if !gone {
            let _ = writeln!(stdout(), "chiltuipa: the player did not end within 5 seconds.");
        }
    } else if playing {
        let in_config = chiltuipa::config::Config::load().background_player;
        let _ = writeln!(stdout(), "{}", if in_config { chiltuipa::player::start::PLAYS_ON_CONFIG } else { chiltuipa::player::start::PLAYS_ON });
    }
    let _ = stdout().flush();
    chiltuipa::overlay::leave_window(app.into_api(), code)
}

/// `chiltuipa player --stop`: the same end as `:qa`, without a window.
fn stop_player() -> ! {
    use chiltuipa::player::start::{paths, stop, Stopped, NOTHING_PLAYING};
    let paths = paths().unwrap_or_else(|why| {
        println!("{why}");
        std::process::exit(1)
    });
    let (text, code) = match stop(&paths, env!("CHILTUIPA_VERSION"), Duration::from_secs(5)) {
        Stopped::Nobody => (NOTHING_PLAYING.to_string(), 0),
        Stopped::Gone => ("The music has stopped.".to_string(), 0),
        Stopped::Terminated => ("The music has stopped (a player of another version was ended).".to_string(), 0),
        Stopped::Still => ("chiltuipa: the player did not end within 5 seconds.".to_string(), 1),
        Stopped::Failed(why) => (format!("chiltuipa: {why}"), 1),
    };
    println!("{text}");
    std::process::exit(code)
}
