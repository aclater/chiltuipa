//! The signals the window reacts to. All of the `unsafe` for them is here (conventions-deviations row 11).
//!
//! The handlers only store a flag; the window's loop looks at the flags between two waits for a key,
//! so nothing but a store runs inside a handler.

use std::sync::atomic::{AtomicBool, Ordering};

static LEAVE: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);

/// True once the terminal was closed or the program was told to end.
pub fn leave_requested() -> bool {
    LEAVE.load(Ordering::Relaxed)
}

/// Asks for a stop as if SIGTSTP had come. Raw mode takes Ctrl+Z from the keyboard, so the key does this.
pub fn request_stop() {
    STOP.store(true, Ordering::Relaxed);
}

/// True once after a stop was asked for, by the signal or by `request_stop`.
pub fn take_stop() -> bool {
    STOP.swap(false, Ordering::Relaxed)
}

#[cfg(unix)]
extern "C" fn on_leave(_: libc::c_int) {
    LEAVE.store(true, Ordering::Relaxed);
}

#[cfg(unix)]
extern "C" fn on_stop(_: libc::c_int) {
    STOP.store(true, Ordering::Relaxed);
}

/// A closed terminal or a stop from outside ends the window in order: the
/// queue is written down and the card given back. A SIGTSTP stops it, in order too.
#[cfg(unix)]
pub fn install() {
    for signal in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] {
        // SAFETY: the handler only stores a flag.
        unsafe { libc::signal(signal, on_leave as *const () as libc::sighandler_t) };
    }
    // SAFETY: the handler only stores a flag.
    unsafe { libc::signal(libc::SIGTSTP, on_stop as *const () as libc::sighandler_t) };
}

/// Really stops the process, the way the shell's job control expects, and returns after SIGCONT.
/// The caller has put the terminal back before and sets it up again after.
#[cfg(unix)]
pub fn stop_now() {
    // SAFETY: back to the default action, which stops the process.
    unsafe { libc::signal(libc::SIGTSTP, libc::SIG_DFL) };
    // SAFETY: a signal to our own process; the call returns once the process is continued.
    unsafe { libc::raise(libc::SIGTSTP) };
    // SAFETY: the handler only stores a flag.
    unsafe { libc::signal(libc::SIGTSTP, on_stop as *const () as libc::sighandler_t) };
}

#[cfg(not(unix))]
pub fn install() {}

#[cfg(not(unix))]
pub fn stop_now() {}
