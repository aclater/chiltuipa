use super::*;

fn server(id: i64, name: &str) -> ServerRow {
    ServerRow {
        id,
        provider: "subsonic".into(),
        name: name.into(),
        product: "Navidrome 0.64.2".into(),
        address: "https://music.example".into(),
        icon: "server".into(),
        reachable: true,
        enabled: true,
        syncing: false,
        tracks: 3,
        albums: 1,
        orphans: 0,
        state: "3 tracks in 1 records".into(),
        unencrypted: false,
    }
}

fn setup(step: &str) -> ServerSetup {
    ServerSetup { step: step.into(), ..ServerSetup::default() }
}

fn type_in(m: &mut Model, text: &str) {
    text.chars().for_each(|c| {
        m.input(Input::Char(c));
    });
}

#[test]
fn rows_say_what_is_wrong_in_words() {
    let mut a = server(1, "Home");
    a.reachable = false;
    let mut b = server(2, "Away");
    b.enabled = false;
    b.unencrypted = true;
    let r = rows(&[a, b]);
    assert_eq!(r[0].marks, "does not answer");
    assert_eq!(r[1].marks, "off, plain http");
    assert_eq!(r[0].name, "Home");
    assert!(r[0].text.starts_with("Navidrome 0.64.2 · https://music.example · "), "{}", r[0].text);
}

#[test]
fn the_list_asks_for_sync_turn_off_and_removal_of_the_row_under_the_cursor() {
    let mut m = Model::new(&[server(1, "A"), server(2, "B")]);
    m.input(Input::Down);
    m.input(Input::Down);
    assert_eq!(m.at, 1);
    assert_eq!(m.input(Input::Char('s')), Request::Sync(2));
    assert_eq!(m.input(Input::Char('d')), Request::Enable(2, false));
    assert_eq!(m.input(Input::Char('x')), Request::AskRemoval(2));
    assert_eq!(m.input(Input::Esc), Request::Close);
}

#[test]
fn removal_names_what_goes_and_needs_a_y() {
    let mut m = Model::new(&[server(7, "Home")]);
    m.confirm_removal(7, r#"{"name":"Home","tracks":12,"albums":3,"plays":0,"playlists":2}"#);
    let Mode::Remove(7, text) = m.mode() else { panic!("{:?}", m.mode) };
    assert!(text.contains("\"Home\"") && text.contains("12 tracks, 3 albums and 2 playlists"), "{text}");
    assert_eq!(m.input(Input::Char('n')), Request::Nothing);
    assert_eq!(m.mode(), &Mode::List);
    m.confirm_removal(7, "{}");
    assert_eq!(m.input(Input::Char('y')), Request::Remove(7));
}

#[test]
fn a_password_is_typed_hidden_and_never_in_a_request_or_in_debug() {
    let mut m = Model::new(&[]);
    m.input(Input::Char('a'));
    assert_eq!(m.input(Input::Char('1')), Request::Begin("subsonic"));
    type_in(&mut m, "https://music.example");
    assert_eq!(m.input(Input::Enter), Request::Address("https://music.example".into()));
    m.follow(&setup("signin"));
    type_in(&mut m, "anna");
    m.input(Input::Tab);
    type_in(&mut m, "hunter2");
    assert_eq!(m.secret_len(), 7);
    let request = m.input(Input::Enter);
    assert_eq!(request, Request::SignIn { user: "anna".into(), as_key: false });
    for text in [format!("{request:?}"), format!("{m:?}"), m.keys(), m.notice.clone(), m.field.clone(), m.user.clone()] {
        assert!(!text.contains("hunter2"), "{text}");
    }
    assert!(m.with_secret(|s| s == "hunter2"));
}

#[test]
fn the_password_is_let_go_when_the_setup_moves_on_fails_or_is_cancelled() {
    for later in [setup("libraries"), setup("done"), setup("idle"), ServerSetup { error: "wrong".into(), ..setup("signin") }] {
        let mut m = Model::new(&[]);
        m.input(Input::Char('a'));
        m.input(Input::Char('2'));
        m.follow(&setup("signin"));
        m.input(Input::Tab);
        type_in(&mut m, "secret");
        assert_eq!(m.secret_len(), 6);
        m.follow(&later);
        assert_eq!(m.secret_len(), 0, "kept at {}", later.step);
    }
    let mut m = Model::new(&[]);
    m.input(Input::Char('a'));
    m.input(Input::Char('2'));
    m.follow(&setup("signin"));
    m.input(Input::Tab);
    type_in(&mut m, "secret");
    assert_eq!(m.input(Input::Esc), Request::CancelSetup);
    assert_eq!((m.secret_len(), m.mode()), (0, &Mode::List));
}

#[test]
fn enter_without_a_password_goes_nowhere_and_the_key_switch_is_only_offered_when_the_server_has_keys() {
    let mut m = Model::new(&[]);
    m.input(Input::Char('a'));
    m.input(Input::Char('1'));
    m.follow(&setup("signin"));
    assert_eq!(m.input(Input::Enter), Request::Nothing);
    m.input(Input::Tab);
    m.input(Input::Tab);
    assert_eq!(m.focus, 0, "two fields without keys");
    m.follow(&ServerSetup { api_key: true, ..setup("signin") });
    m.input(Input::Tab);
    m.input(Input::Tab);
    m.input(Input::Char(' '));
    assert!(m.as_key);
}

#[test]
fn libraries_are_all_chosen_at_first_and_space_turns_one_off() {
    let mut m = Model::new(&[]);
    m.input(Input::Char('a'));
    m.input(Input::Char('1'));
    let choices = vec![("a".to_string(), "Music".to_string(), String::new()), ("b".to_string(), "Live".to_string(), String::new())];
    m.follow(&ServerSetup { choices, ..setup("libraries") });
    m.input(Input::Down);
    m.input(Input::Char(' '));
    assert_eq!(m.input(Input::Enter), Request::Libraries(vec!["a".into()]));
}

#[test]
fn a_busy_setup_takes_no_keys_but_escape_and_done_says_which_server_was_added() {
    let mut m = Model::new(&[]);
    m.input(Input::Char('a'));
    m.input(Input::Char('1'));
    type_in(&mut m, "x.example");
    m.follow(&ServerSetup { busy: true, ..setup("address") });
    assert_eq!(m.input(Input::Enter), Request::Nothing);
    m.follow(&ServerSetup { product: "Home".into(), ..setup("done") });
    assert_eq!((m.mode(), m.notice.as_str()), (&Mode::List, "Added \"Home\"."));
}

#[test]
fn the_secret_prints_nothing() {
    let mut s = Secret::default();
    s.push('x');
    assert_eq!(format!("{s:?}"), "Secret(hidden)");
}
