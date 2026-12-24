//! Whatever bytes a terminal (or a program standing in for one) answers to
//! the questions of `term::probe`.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let (name, _, cell) = chiltuipa::term::read_terminal_answers(data);
    if let Some((width, height)) = cell {
        assert!(width > 2 && height > 4);
    }
    let _ = chiltuipa::term::shapes(&name);
    let _ = chiltuipa::term::shapes(&String::from_utf8_lossy(data));
    let _ = chiltuipa::term::Wanted::named(&String::from_utf8_lossy(data));
});
