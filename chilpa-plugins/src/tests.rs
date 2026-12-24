use super::*;

const DOC: &str = r#"{"installed":[
 {"id":"a.one","name":"One","version":"1.0","description":"first","enabled":true,"state":"fine","problem":"","permissions":["read the library"]},
 {"id":"b.two","name":"Two","version":"2.1","description":"","enabled":false,"state":"fine","problem":"does not start","permissions":["use the network: example.org","write a folder"]},
 {"name":"no id"}],
 "approval":null,"error":""}"#;

fn page() -> Model {
    Model::new(read(DOC).unwrap())
}

fn review_of(id: &str) -> Snapshot {
    let mut s = read(DOC).unwrap();
    s.approval = Some((id.into(), vec!["use the network: example.org".into()], "rev1".into()));
    s
}

#[test]
fn rows_without_an_id_are_left_out_and_text_is_kept() {
    let s = read(DOC).unwrap();
    assert_eq!(s.items.len(), 2);
    assert_eq!(s.items[1].permissions.len(), 2);
    assert_eq!(read("not json"), Err(Error::NotJson));
    assert_eq!(read("{}").unwrap(), Snapshot::default());
}

#[test]
fn turning_off_a_plugin_that_is_on_needs_no_review() {
    let mut p = page();
    assert_eq!(p.input(Input::Toggle), Request::Disable("a.one".into()));
}

#[test]
fn turning_on_shows_the_permissions_first_and_enables_only_with_yes() {
    let mut p = page();
    p.input(Input::Down);
    assert_eq!(p.input(Input::Toggle), Request::Review("b.two".into()));
    assert!(p.asking());
    // Nothing is enabled before the facade's review arrived, whatever is pressed.
    assert_eq!(p.input(Input::Yes), Request::Nothing);
    p.update(review_of("b.two"));
    let (lines, _) = p.lines(20);
    assert!(lines.contains(&Line::Note("use the network: example.org".into())));
    assert_eq!(p.input(Input::Yes), Request::Enable { id: "b.two".into(), revision: "rev1".into() });
    assert!(!p.asking());
}

#[test]
fn a_review_for_another_plugin_does_not_open_the_question() {
    let mut p = page();
    p.input(Input::Down);
    p.input(Input::Toggle);
    p.update(review_of("a.one"));
    assert_eq!(p.input(Input::Yes), Request::Nothing);
}

#[test]
fn no_and_escape_leave_the_plugin_off_and_the_page_open() {
    let mut p = page();
    p.input(Input::Down);
    p.input(Input::Toggle);
    p.update(review_of("b.two"));
    assert_eq!(p.input(Input::Esc), Request::Nothing);
    assert!(!p.asking());
    assert_eq!(p.input(Input::Esc), Request::Close);
}

#[test]
fn removing_asks_once_more() {
    let mut p = page();
    assert_eq!(p.input(Input::Remove), Request::Nothing);
    assert_eq!(p.input(Input::Down), Request::Nothing);
    assert_eq!(p.input(Input::Yes), Request::Uninstall("a.one".into()));
    p.input(Input::Remove);
    assert_eq!(p.input(Input::No), Request::Nothing);
    assert!(!p.asking());
}

#[test]
fn the_cursor_stays_on_its_plugin_and_a_vanished_one_closes_the_question() {
    let mut p = page();
    p.input(Input::Down);
    p.input(Input::Remove);
    let mut s = read(DOC).unwrap();
    s.items.remove(1);
    p.update(s);
    assert_eq!(p.current().unwrap().id, "a.one");
    assert!(!p.asking());
    assert_eq!(p.notice, "The plugin you were on is gone.");
}

#[test]
fn an_error_of_the_plugin_centre_reaches_the_notice() {
    let mut s = read(DOC).unwrap();
    s.error = "The plugin could not start.".into();
    let mut p = page();
    p.update(s);
    assert_eq!(p.notice, "The plugin could not start.");
}

#[test]
fn an_empty_list_has_no_cursor_and_escape_closes() {
    let mut p = Model::new(Snapshot::default());
    assert!(p.current().is_none());
    assert_eq!(p.input(Input::Toggle), Request::Nothing);
    let (lines, at) = p.lines(5);
    assert_eq!((lines.len(), at), (1, None));
    assert_eq!(p.input(Input::Esc), Request::Close);
}

#[test]
fn the_cursor_row_is_always_in_a_short_window() {
    let mut p = page();
    p.input(Input::End);
    let (lines, at) = p.lines(2);
    assert!(lines.len() <= 2);
    assert!(matches!(lines[at.unwrap()], Line::Row { selected: true, .. }));
}
