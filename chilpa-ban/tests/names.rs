use chilpa_ban::Names;

fn names() -> Names {
    ["Nebelkrähe"].into_iter().collect()
}

fn alone(credit: &str, title: &str) -> bool {
    names().bans(credit, title, |_| Vec::new())
}

#[test]
fn the_artist_is_known_by_every_spelling_of_the_name() {
    for credit in ["Nebelkrähe", "THE NEBELKRAHE", "nebelkra\u{308}he", "Nebelkrähe, The", " nebelkrähe "] {
        assert!(alone(credit, "Song"), "{credit}");
    }
}

#[test]
fn a_stated_guest_counts_in_the_credit_and_in_the_title() {
    assert!(alone("Otto Quill feat. Nebelkrähe", "Song"));
    assert!(alone("Otto Quill ft. Ada Moss, Nebelkrähe", "Song"));
    assert!(alone("Otto Quill; Nebelkrähe", "Song"));
    assert!(alone("Otto Quill", "Song (feat. Nebelkrähe)"));
    assert!(alone(&format!("{} feat. Nebelkrähe", "Reed Oak, ".repeat(400).trim_end_matches(", ")), "Song"), "a long credit hides nobody");
}

#[test]
fn a_name_is_taken_as_a_whole_and_the_list_decides_who_is_named() {
    assert!(!alone("Nebelkrähenflug", "Song"));
    assert!(!alone("Otto Quill", "Nebelkrähe"));
    assert!(!Names::default().bans("Nebelkrähe", "Song", |_| Vec::new()));
    assert!(!alone("Nebelkrähe & Otto Quill", "Song"), "one name unless somebody knows it is two");
    assert!(names().bans("Nebelkrähe & Otto Quill", "Song", |_| vec!["Nebelkrähe".into(), "Otto Quill".into()]));
}

#[test]
fn the_parts_are_asked_only_when_a_name_of_the_list_stands_in_the_credit() {
    names().bans("Otto Quill & Ada Moss", "Song", |_| panic!("nobody on the list is in this credit"));
}

#[test]
fn only_a_name_that_is_new_can_ban_what_was_allowed() {
    let before: Names = ["Nebelkrähe", "Otto Quill"].into_iter().collect();
    assert!(!names().adds_to(&before), "a shorter list adds nothing");
    assert!(before.adds_to(&names()));
    assert!(names().adds_to(&Names::default()));
}
