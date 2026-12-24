//! Any bytes as the text of a link or a path give a target or an error, and an accepted link is
//! plain ASCII without controls.
#![no_main]

use chilpa_open::{check_link, parse, Target};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    if let Ok(link) = check_link(&text) {
        assert!(link.is_ascii() && !link.chars().any(char::is_control) && link.len() <= 4 * chilpa_open::MAX_LINK);
    }
    if let Ok(Target::Paths(paths)) = parse(&text, None) {
        assert!(!paths.is_empty());
    }
});
