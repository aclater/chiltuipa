//! `chiltuipa`: Chilpa in a terminal.

use chilpa_api::Chilpa;
use chiltuipa::app::App;
use chiltuipa::reader::{Reader, Wanted};
use chiltuipa::{term, ui};
use crossterm::event::{self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyEventKind, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen};
use crossterm::execute;
use std::io::{stdin, stdout, IsTerminal, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// How often the facade is asked what happened: the desktop's own tick.
const TICK: Duration = Duration::from_millis(250);
/// The same while a cover or a page is on its way.
const SOON: Duration = Duration::from_millis(20);

/// When a picture sent through tmux has arrived.
const SETTLED: Duration = Duration::from_millis(300);

static LEAVE: AtomicBool = AtomicBool::new(false);
/// A stop (SIGTSTP) came in: the terminal is given back before the process stops.
static SUSPEND: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct Options {
    add: Vec<PathBuf>,
    output: Option<String>,
    outputs: bool,
    art: term::Wanted,
    reader: Option<Wanted>,
    probe: bool,
    no_mouse: bool,
    /// What was given to play: files and folders, or one link.
    open: Option<chilpa_open::Target>,
    upgrade_library: bool,
    /// The words of `--play`, and those of `--swarm`.
    play: Option<String>,
    swarm: Option<String>,
    #[cfg_attr(not(unix), allow(dead_code))]
    log: Option<PathBuf>,
}

/// Text that is read by another program (`man`, a shell, a package build): a short write is an error, a reader that
/// stops early (`| head`) is no reason to panic.
fn print_and_leave(text: &str) -> ! {
    let mut out = stdout();
    std::process::exit(i32::from(out.write_all(text.as_bytes()).and_then(|()| out.flush()).is_err()))
}

fn options() -> Result<Options, String> {
    let mut found = Options::default();
    let mut args = std::env::args_os().skip(1);
    let mut words: Vec<String> = Vec::new();
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{} needs a value", arg.to_string_lossy()));
        match arg.to_str() {
            Some("--add") => found.add.push(value()?.into()),
            Some("--output") => found.output = Some(value()?.to_string_lossy().into_owned()),
            Some("--outputs") => found.outputs = true,
            Some("--art") => found.art = value()?.to_str().and_then(term::Wanted::named).ok_or("--art takes auto, kitty, iterm, sixel, cells or off")?,
            Some("--screen-reader") => found.reader = Some(value()?.to_str().and_then(Wanted::named).ok_or("--screen-reader takes auto, on or off")?),
            Some("--play") => found.play = Some(value()?.to_string_lossy().into_owned()),
            Some("--swarm") => found.swarm = Some(value()?.to_string_lossy().into_owned()),
            Some("--probe") => found.probe = true,
            Some("--no-mouse") => found.no_mouse = true,
            Some("--upgrade-library") => found.upgrade_library = true,
            Some("--log") => found.log = Some(value()?.into()),
            // After "--" every word is a file, also one that looks like an option.
            Some("--") => {
                for rest in args.by_ref() {
                    words.push(rest.to_str().ok_or("a name that is not text cannot be opened")?.to_string());
                }
            }
            Some(word) if !word.starts_with('-') => words.push(word.to_string()),
            Some("--man") => { print_and_leave(&chiltuipa::cli::man(env!("CHILTUIPA_VERSION"))) }
            Some("--completion") => {
                let shell = value()?;
                match shell.to_str().and_then(chiltuipa::cli::completion) {
                    Some(text) => print_and_leave(&text),
                    None => return Err("--completion takes bash, zsh or fish".into()),
                }
            }
            Some("--help" | "-h") => { println!("{}", chiltuipa::cli::help()); std::process::exit(0) }
            Some("--version") => { println!("chiltuipa {} ({})", env!("CHILTUIPA_VERSION"), env!("CHILTUIPA_COMMIT")); std::process::exit(0) }
            _ => return Err(format!("unknown option {}\n\n{}", chilpa_open::plain(&arg.to_string_lossy().escape_debug().to_string(), 100), chiltuipa::cli::help())),
        }
    }
    if (found.play.is_some() || found.swarm.is_some()) && !words.is_empty() {
        return Err("--play and --swarm take words, not files: give the words in one piece, for example --play \"hip hop christmas\"".into());
    }
    if found.play.is_some() && found.swarm.is_some() {
        return Err("--play and --swarm do not go together: --play chooses what fits the words, --swarm always starts a Song Swarm".into());
    }
    if found.swarm.as_deref().is_some_and(|words| words.trim().is_empty()) {
        return Err("--swarm needs words to start from, for example --swarm \"ball and biscuit\"".into());
    }
    found.open = given(&words)?;
    Ok(found)
}

fn main() {
    let started = Instant::now();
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
    // Chilpa itself may be open, in a window or in the tray: it is not asked
    // for anything. Two of these programs on one profile are one too many, so
    // the profile is locked first.
    let _only = match chiltuipa::overlay::enter() {
        Ok(lock) => lock,
        Err(why) => {
            println!("{why}");
            std::process::exit(1);
        }
    };
    // Asked early and answered on a thread of its own, so the first page is already the right one and nothing waits.
    let asked = std::env::var("CHILTUIPA_SCREEN_READER").ok().and_then(|how| Wanted::named(&how));
    let reader = Reader::new(options.reader.or(asked).unwrap_or(chiltuipa::config::Config::load().screen_reader));
    // Chilpa's library is looked at before anything opens it, and is never
    // upgraded from here unless that was asked for.
    let mut upgrading = false;
    if let Some(file) = chiltuipa::overlay::existing_library() {
        use chiltuipa::overlay::{Gate, SCHEMA_WE_NEED};
        match chiltuipa::overlay::gate(&file) {
            Gate::Go => {}
            Gate::Unreadable => {
                println!("chiltuipa: Chilpa's library {} cannot be read (empty, cut short or not a library). Nothing was changed. Start Chilpa once, or restore the library from a backup.", file.display());
                std::process::exit(1);
            }
            Gate::TooNew(have) => {
                println!("chiltuipa: Chilpa's library is from a newer Chilpa (library version {have}; this chiltuipa understands up to {SCHEMA_WE_NEED}). Nothing was changed.\nUpdate chiltuipa to the newest version (your package manager, or the Flatpak), then start it again.");
                std::process::exit(1);
            }
            Gate::TooOld(have) => {
                if !options.upgrade_library {
                    println!("chiltuipa: Chilpa's library is from an older Chilpa (library version {have}; this chiltuipa needs {SCHEMA_WE_NEED}). Nothing was changed.\nTo go on, do one of these:\n  1. Start the desktop Chilpa 0.1.6 or newer once: it updates the library itself.\n  2. Run: chiltuipa --upgrade-library\n     It asks first, keeps a copy of the library beside it (library.db.before-upgrade) and ends with \"Start chiltuipa again.\"\nAfterwards an older desktop Chilpa (before 0.1.6) refuses the library and says to update it: it does not write to it.");
                    std::process::exit(1);
                }
                if chiltuipa::overlay::chilpa_running() {
                    println!("chiltuipa: Chilpa is running. Close it before the library is upgraded; nothing was changed.");
                    std::process::exit(1);
                }
                println!("Chilpa's library is version {have}. chiltuipa will upgrade it to {SCHEMA_WE_NEED}.\nA copy of the library from before is kept at {}.\nA desktop Chilpa older than 0.1.6 will refuse the upgraded library and ask you to update it; to go back to it, put the copy back in place of library.db (with Chilpa closed).\nType yes to go on:", before_upgrade(&file).display());
                let mut answer = String::new();
                let _ = std::io::stdin().read_line(&mut answer);
                if answer.trim() != "yes" {
                    println!("Nothing was changed.");
                    std::process::exit(1);
                }
                upgrading = true;
            }
        }
    }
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
    // The library is opened here, on this thread, before any thread of Chilpa starts; a new profile has its library made now.
    // Otherwise the plugin thread and this thread both open a library that does not exist yet; the one that looks between two
    // steps of its creation is refused ("this library has to be updated first") and the notice stays on the bottom line.
    let _ = api.stats();
    // Not start_services: it also starts Chilpa's own media controls, which call themselves Chilpa.
    // The library is current here (the gate above); each of these returns at once while the facade says the library is upgrading.
    // The words of --play are understood before the window opens, so that nothing that fits leaves the shell an error code.
    let begin = match (&options.play, &options.swarm) {
        (Some(words), _) => Some(chiltuipa::app::play_words::understand(&mut api, words)),
        (None, Some(words)) => Some(chiltuipa::app::play_words::understand_swarm(&mut api, words)),
        _ => None,
    };
    if let Some(chiltuipa::app::play_words::Outcome::Nothing(why)) = &begin {
        chilpa_api::startup_chain::mark_healthy();
        println!("chiltuipa: {why}");
        std::process::exit(3);
    }
    api.start_plugins();
    api.start_scrobbling();
    api.start_servers();
    if let Some(output) = &options.output {
        api.use_output(output, false);
    }
    let ended = window(api, &options, reader, started, begin);
    settle_settings();
    if let Err(why) = ended {
        let _ = writeln!(stdout(), "chiltuipa: {why}");
        std::process::exit(1);
    }
}

fn window(api: Chilpa, options: &Options, reader: Reader, started: Instant, begin: Option<chiltuipa::app::play_words::Outcome>) -> std::io::Result<()> {
    on_signals();
    enable_raw_mode()?;
    let restore = Restore;
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        put_back();
        hook(panic);
    }));
    let terminal = term::probe(options.art);
    let every_key = crossterm::terminal::supports_keyboard_enhancement().unwrap_or(false);
    eprintln!("chiltuipa: {} every_key={every_key}", terminal.said());
    execute!(stdout(), EnterAlternateScreen, EnableBracketedPaste)?;
    if every_key {
        execute!(stdout(), PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES))?;
    }
    // Each frame reaches the terminal in one write, so nobody sees or hears half of one.
    let whole = chiltuipa::whole::Whole::default();
    let mut out = chiltuipa::whole::terminal()?;
    let mut screen = ratatui::Terminal::new(ratatui::backend::CrosstermBackend::new(whole.clone()))?;
    let mut app = App::new(api, terminal, every_key);
    app.reader = reader;
    if app.reader.woke() || app.reader.on {
        app.gallery.renew(chiltuipa::art::Kind::Off);
    }
    app.pointer.refused = options.no_mouse;
    app.mouse_start();
    if let Some(outcome) = begin {
        app.play_begin(outcome);
    } else if let Some(given) = &options.open {
        app.open_given(given);
    }
    let mut media = chiltuipa::media::start();
    let mut drawn = Vec::new();
    let mut draw = true;
    let mut first = true;
    let mut again = None;
    let mut picture_again = chiltuipa::whole::Again::default();
    let mut adding: std::collections::VecDeque<PathBuf> = options.add.iter().cloned().collect();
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
            let carried = whole.send(&mut out)?;
            // kitty draws the cells of a new picture only when they are written once more.
            picture_again.sent(carried, Instant::now());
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
        if picture_again.due(Instant::now()) {
            draw = true;
        }
        let mut size_changed = false;
        // Keys typed while the terminal was asked something were read by `term`.
        let replayed = chiltuipa::typed::replay(&mut app);
        draw |= replayed;
        let wait = if replayed { Duration::ZERO } else if app.busy() || picture_again.waiting() { SOON } else { TICK };
        // Every key that is waiting is taken before anything is drawn.
        // Waited for here and not in crossterm, which reads a terminal that
        // went away for ever.
        if !keys_within(wait) {
            break;
        }
        if SUSPEND.swap(false, Ordering::Relaxed) {
            suspend(every_key);
            app.mouse_resume();
            screen.clear()?;
            draw = true;
        }
        while event::poll(Duration::ZERO)? {
            match event::read()? {
                Event::Key(key) if key.kind != KeyEventKind::Release => { draw = true; app.key(key) }
                Event::Paste(text) => { draw = true; app.paste(&text) }
                Event::Resize(..) => { draw = true; size_changed = true }
                // Only what the mouse changed is drawn: a report that does nothing wakes nothing.
                Event::Mouse(report) => draw |= app.mouse(report),
                _ => draw = true,
            }
            if app.quit {
                break;
            }
        }
        draw |= app.wheel();
        if size_changed {
            resized(&mut app, options);
        }
        draw |= app.tick();
        if app.reader.woke() {
            app.gallery.renew(chiltuipa::art::Kind::Off);
            app.notice = app.api.t("Screen reader mode is on");
            draw = true;
        }
        if let Some(media) = media.as_mut() {
            media.sync(&mut app);
        }
        draw |= chiltuipa::adding::next(&mut app.api, &mut adding);
    }
    let _ = write!(stdout(), "{}", app.gallery.kind().farewell());
    let _ = stdout().flush();
    drop(restore);
    settle_settings();
    // Closing waits for the player and the card; past three seconds the
    // process leaves anyway, as the desktop does.
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(3));
        std::process::exit(0);
    });
    drop(app);
    Ok(())
}

/// Chilpa keeps a setting in memory at once and writes the file from a thread of its own; a process that ends
/// first loses the last change (a volume set and `:q` at once). Every way out of the window waits for that
/// thread, as Chilpa's own window does, but for no longer than two seconds.
fn settle_settings() {
    chilpa_api::settle_preferences(Duration::from_secs(2));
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
        app.gallery.renew(if app.reader.on { chiltuipa::art::Kind::Off } else { app.terminal.art.clone() });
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
    let _ = execute!(stdout(), chiltuipa::app::Release, PopKeyboardEnhancementFlags, DisableBracketedPaste, LeaveAlternateScreen, crossterm::cursor::Show);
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
    extern "C" fn stop(_: libc::c_int) {
        SUSPEND.store(true, Ordering::Relaxed);
    }
    // SAFETY: the handler only stores a flag.
    unsafe { libc::signal(libc::SIGTSTP, stop as *const () as libc::sighandler_t) };
}

/// The terminal is given back, the process stops until it is continued, and the terminal is taken
/// again: a shell that gets the terminal after a stop must not find the mouse still reporting.
#[cfg(unix)]
fn suspend(every_key: bool) {
    put_back();
    // SAFETY: raising a signal on this process; SIGSTOP cannot be caught.
    unsafe { libc::raise(libc::SIGSTOP) };
    let _ = enable_raw_mode();
    let _ = execute!(stdout(), EnterAlternateScreen, EnableBracketedPaste);
    if every_key {
        let _ = execute!(stdout(), PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES));
    }
}

#[cfg(not(unix))]
fn suspend(_: bool) {}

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
            println!("chiltuipa: the library upgrade failed: {}", view["message"].as_str().unwrap_or_default().escape_debug());
            let copy = chiltuipa::overlay::existing_library().map(|file| before_upgrade(&file));
            println!("Nothing was lost: the library is as it was, or stopped at a step that Chilpa carries on from. Free disk space (the upgrade needs room for a second copy of the library), then run `chiltuipa --upgrade-library` again.{}", copy.filter(|copy| copy.exists()).map(|copy| format!(" The copy from before the upgrade is at {}.", copy.display())).unwrap_or_default());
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

/// What the words that are no option ask for: one link, or files and folders. Checked here, before
/// the terminal changes, so a wrong word is said on the plain screen.
fn given(words: &[String]) -> Result<Option<chilpa_open::Target>, String> {
    if words.is_empty() {
        return Ok(None);
    }
    let home = std::env::var_os("HOME").map(PathBuf::from);
    // A link is never echoed back: it may carry a password.
    if let [one] = words {
        if chilpa_open::looks_like_link(one) {
            return chilpa_open::parse(one, home.as_deref()).map(Some).map_err(|why| why.to_string());
        }
    }
    // Words that look like a link are left out of the message: they may carry a password.
    let shown = |why: chilpa_open::OpenError| {
        let seen: Vec<String> = words.iter().map(|w| if chilpa_open::looks_like_link(w) { "(a link)".to_string() } else { w.escape_debug().to_string() }).collect();
        format!("{why}: {}", chilpa_open::plain(&seen.join(" "), 200))
    };
    chilpa_open::check_paths(words).map(|paths| Some(chilpa_open::Target::Paths(paths))).map_err(shown)
}

/// Where Chilpa's own upgrade keeps the copy of a library (`library.db.before-upgrade`, beside it).
fn before_upgrade(library: &std::path::Path) -> std::path::PathBuf {
    let mut name = library.file_name().unwrap_or_default().to_os_string();
    name.push(".before-upgrade");
    library.with_file_name(name)
}
