//! The parsers on any text.

use chilpa_playlists::{clean, parse, Choice, Command, Picker, Target, MAX_NAME};
use proptest::prelude::*;

proptest! {
    #[test]
    fn a_clean_name_is_trimmed_plain_and_stays_the_same(text in ".{0,300}") {
        if let Ok(name) = clean(&text) {
            prop_assert_eq!(name.trim(), name.as_str());
            prop_assert!(!name.is_empty() && name.chars().count() <= MAX_NAME);
            prop_assert!(!name.chars().any(char::is_control));
            prop_assert_eq!(clean(&name).as_deref(), Ok(name.as_str()));
        }
    }

    #[test]
    fn the_command_parser_never_panics_and_names_come_out_clean(text in "\\PC{0,120}", verb in prop::sample::select(vec!["playlist new ", "playlist create ", "playlist add ", "playlists ", "playlist "])) {
        let _ = parse(&text);
        match parse(&format!("{verb}{text}")) {
            Ok(Some(Command::New(name))) => prop_assert_eq!(clean(&name).as_deref(), Ok(name.as_str())),
            Ok(Some(Command::Add(typed))) => prop_assert!(!typed.chars().any(char::is_control)),
            _ => {}
        }
    }

    #[test]
    fn a_line_not_about_playlists_is_left_alone(text in "[a-oq-z][a-z ]{0,30}") {
        prop_assume!(!text.starts_with("playlist"));
        prop_assert_eq!(parse(&text), Ok(None));
    }

    #[test]
    fn the_picker_cursor_stays_on_a_row_and_a_choice_is_one_of_the_rows(
        names in prop::collection::vec("[A-Za-z ]{1,12}", 0..6),
        typed in "\\PC{0,20}",
        downs in 0usize..10,
    ) {
        let targets: Vec<Target> = names.iter().enumerate().map(|(i, name)| Target { id: i as i64 + 1, name: name.clone(), present: 0, accepts: i % 2 == 0 }).collect();
        let mut picker = Picker::new(targets.clone(), &typed);
        for _ in 0..downs {
            picker.down();
        }
        let rows = picker.rows();
        prop_assert!(rows.is_empty() || picker.cursor() < rows.len());
        match picker.choice() {
            Ok(Choice::Existing(id)) => prop_assert!(targets.iter().any(|t| t.id == id && t.accepts)),
            Ok(Choice::New(name)) => prop_assert_eq!(clean(&name).as_deref(), Ok(name.as_str())),
            Err(_) => {}
        }
    }
}
