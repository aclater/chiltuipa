use chilpa_open::*;
use std::path::PathBuf;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("chilpa-open-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_link_is_https_with_a_host_and_nothing_hidden() {
    assert_eq!(check_link(" https://example.org/a b ").unwrap(), "https://example.org/a%20b");
    assert_eq!(check_link("http://example.org/a"), Err(OpenError::NotHttps));
    assert_eq!(check_link("ftp://example.org"), Err(OpenError::NotHttps));
    assert_eq!(check_link("https://user:pw@example.org/"), Err(OpenError::BadLink));
    assert_eq!(check_link("https://user@example.org/"), Err(OpenError::BadLink));
    assert_eq!(check_link("https://"), Err(OpenError::BadLink));
    assert_eq!(check_link("not a link"), Err(OpenError::BadLink));
    assert_eq!(check_link("  "), Err(OpenError::Empty));
    assert_eq!(check_link(&format!("https://example.org/{}", "a".repeat(MAX_LINK))), Err(OpenError::TooLong));
}

#[test]
fn a_link_comes_back_as_plain_ascii_without_controls_or_bidi_marks() {
    let found = check_link("https://example.org/\u{202e}x\u{7}y\n\u{0}").unwrap();
    assert!(found.is_ascii() && !found.chars().any(char::is_control), "{found:?}");
}

#[test]
fn paths_must_exist_and_carry_no_controls() {
    let dir = scratch("paths");
    let file = dir.join("a.flac");
    std::fs::write(&file, b"x").unwrap();
    let (d, f) = (dir.to_string_lossy().into_owned(), file.to_string_lossy().into_owned());
    assert_eq!(check_paths(&[&d, &f]).unwrap().len(), 2);
    assert_eq!(check_paths(&[format!("{d}/nope")]), Err(OpenError::Missing));
    assert_eq!(check_paths(&[format!("{d}\n{f}")]), Err(OpenError::BadPath));
    assert_eq!(check_paths(&["a\u{1b}[2J"]), Err(OpenError::BadPath));
    assert_eq!(check_paths::<&str>(&[]), Err(OpenError::Empty));
    assert_eq!(check_paths(&[""]), Err(OpenError::Empty));
    assert_eq!(check_paths(&vec![d.as_str(); MAX_PATHS + 1]), Err(OpenError::TooMany));
    assert_eq!(check_paths(&["a".repeat(MAX_PATH + 1)]), Err(OpenError::TooLong));
    assert_eq!(launch_text(&check_paths(&[&d, &f]).unwrap()), format!("{d}\n{f}"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_text_is_a_link_or_a_path_and_quotes_and_home_are_undone() {
    let dir = scratch("parse");
    let d = dir.to_string_lossy().into_owned();
    assert_eq!(parse(&format!("\"{d}\""), None).unwrap(), Target::Paths(vec![dir.clone()]));
    assert_eq!(parse("'https://example.org/x'", None).unwrap(), Target::Link("https://example.org/x".into()));
    assert_eq!(parse("HTTPS://example.org/x", None).unwrap(), Target::Link("https://example.org/x".into()));
    assert_eq!(parse("http://example.org/x", None), Err(OpenError::NotHttps));
    let home = dir.parent().unwrap();
    let name = dir.file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!(parse(&format!("~/{name}"), Some(home)).unwrap(), Target::Paths(vec![dir.clone()]));
    assert_eq!(parse("~/nothing-here", None), Err(OpenError::Missing));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn every_error_has_a_sentence() {
    for e in [OpenError::Empty, OpenError::NotHttps, OpenError::BadLink, OpenError::TooLong, OpenError::TooMany, OpenError::BadPath, OpenError::Missing] {
        assert!(!e.to_string().is_empty());
    }
}

#[test]
fn odd_text_never_panics() {
    for text in ["", "\u{0}", "https:", "https://", "http:", "~", "~/", "\"", "'\"", "é", "https://[::1", "https://a:99999999/", "💥".repeat(3000).as_str()] {
        let _ = parse(text, None);
        let _ = check_link(text);
    }
}
