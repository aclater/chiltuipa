use super::*;

/// A found answer with two timed lines and a Spanish translation of the second.
pub const SYNCED: &str = r#"{"status":"found","source":"Local file","revision":"3","can_change_source":true,"notice":"",
"translation":0,"document":{"schema":1,"timing":"line","lines":[{"start_ms":1000,"text":"First line"},{"start_ms":65000,"text":"Second line"}],
"layers":[{"kind":"translation","language":"es","lines":[{"line":1,"text":"Segunda linea"}]}]}}"#;

#[test]
fn synced_lines_carry_their_times_and_the_sung_one_is_marked() {
    let page = parse(SYNCED).unwrap();
    assert!(page.synced && page.can_change_source);
    let out = rows(&page, 1);
    let keys: Vec<&str> = out.rows.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(&keys[2..], ["00:01", "> 01:05", "->"]);
    assert_eq!(out.focus, 3);
    assert_eq!(out.rows[4].1, "Segunda linea");
}

#[test]
fn no_line_is_marked_before_the_first_one() {
    let out = rows(&parse(SYNCED).unwrap(), -1);
    assert!(out.rows.iter().all(|(k, _)| !k.starts_with('>')));
}

#[test]
fn plain_lyrics_are_numbered_and_say_they_do_not_follow() {
    let page = parse(r#"{"status":"found","document":{"lines":[{"text":"a"},{"text":"b"}]}}"#).unwrap();
    assert!(!page.synced);
    let out = rows(&page, 0);
    assert_eq!(out.rows.last().unwrap(), &("2".to_string(), "b".to_string()));
    assert!(out.rows.iter().all(|(k, _)| !k.is_empty()));
}

#[test]
fn states_without_lyrics_are_one_row() {
    for (said, status) in [("", Status::Idle), (r#"{"status":"searching"}"#, Status::Searching), (r#"{"status":"none"}"#, Status::None), (r#"{"status":"failed","notice":"x"}"#, Status::Failed)] {
        let page = parse(said).unwrap();
        assert_eq!(page.status, status);
        assert!(!rows(&page, 0).rows.is_empty());
    }
}

#[test]
fn odd_answers_never_panic() {
    assert_eq!(parse("[1]"), Err(Error::NotAnObject));
    assert_eq!(parse("{"), Err(Error::NotAnObject));
    let page = parse(r#"{"status":"found","translation":9,"document":{"lines":[{"start_ms":-4,"text":5},7]}}"#).unwrap();
    assert_eq!(page.lines.len(), 2);
    assert!(rows(&page, 99).focus < rows(&page, 99).rows.len());
}
