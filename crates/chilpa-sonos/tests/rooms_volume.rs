//! Rooms, groups and volume against the simulated speaker on the loopback address.
mod common;
use chilpa_sonos::{topology, volume::{self, Level}, Error};
use common::Sim;

const UUID: &str = "RINCON_000E58A1B2C301400";
fn sim() -> Sim { Sim::start(UUID, "Living Room") }

#[test]
fn the_household_is_read_from_one_speaker() {
    let sim = sim();
    let t = topology::fetch(&sim.speaker()).unwrap();
    assert_eq!(t.groups.len(), 2);
    assert_eq!(t.group_of("RINCON_KITCHEN01400").unwrap().rooms(), ["Living Room", "Kitchen"]);
    let (group, bedroom) = t.room("Bedroom").unwrap();
    assert!(bedroom.stereo_pair());
    assert_eq!(group.coordinator, "RINCON_BEDL01400");
}
#[test]
fn a_changed_group_shows_up_at_the_next_read() {
    let sim = sim();
    let before = topology::fetch(&sim.speaker()).unwrap();
    sim.state.lock().unwrap().topology = before_without_kitchen();
    let after = topology::fetch(&sim.speaker()).unwrap();
    assert_eq!(before.group_of("RINCON_LIVING01400").unwrap().members.len(), 2);
    assert_eq!(after.group_of("RINCON_LIVING01400").unwrap().members.len(), 1);
}
fn before_without_kitchen() -> String {
    let text = include_str!("fixtures/zone_group_state.xml");
    text.lines().filter(|l| !l.contains("RINCON_KITCHEN01400")).collect::<Vec<_>>().join("\n")
}
#[test]
fn joining_and_leaving_send_the_documented_calls() {
    let sim = sim();
    topology::join(&sim.speaker(), "RINCON_OTHER01400").unwrap();
    assert_eq!(sim.state.lock().unwrap().uri, "x-rincon:RINCON_OTHER01400");
    topology::leave(&sim.speaker()).unwrap();
    assert_eq!(sim.state.lock().unwrap().uri, "");
    let s = sim.speaker();
    let before = sim.log.lock().unwrap().requests.len();
    assert_eq!(topology::join(&s, "x</CurrentURI><evil/>"), Err(Error::Protocol));
    assert_eq!(sim.log.lock().unwrap().requests.len(), before);
}
#[test]
fn player_and_group_volume_are_separate() {
    let sim = sim();
    let s = sim.speaker();
    assert_eq!(volume::player(&s).unwrap().percent(), 20);
    volume::set_player(&s, Level::new(35).unwrap()).unwrap();
    assert_eq!(volume::player(&s).unwrap().percent(), 35);
    assert_eq!(volume::group(&s).unwrap().percent(), 25);
    volume::set_group(&s, Level::new(60).unwrap()).unwrap();
    assert_eq!((volume::player(&s).unwrap().percent(), volume::group(&s).unwrap().percent()), (35, 60));
    assert_eq!(volume::step_group(&s, 50).unwrap().percent(), 100);
    assert_eq!(volume::step_group(&s, -100).unwrap().percent(), 0);
    assert_eq!(volume::step_group(&s, i8::MIN), Err(Error::Protocol));
}
#[test]
fn mute_is_read_and_set() {
    let sim = sim();
    let s = sim.speaker();
    assert!(!volume::player_muted(&s).unwrap());
    volume::set_player_muted(&s, true).unwrap();
    assert!(volume::player_muted(&s).unwrap());
    volume::set_group_muted(&s, true).unwrap();
    assert!(volume::group_muted(&s).unwrap());
}
#[test]
fn a_refusal_is_a_fault_with_its_code() {
    let sim = sim();
    sim.state.lock().unwrap().fault = Some(701);
    assert_eq!(volume::player(&sim.speaker()), Err(Error::Fault(701)));
    assert_eq!(topology::fetch(&sim.speaker()), Err(Error::Fault(701)));
}
#[test]
fn nonsense_from_a_speaker_is_an_error_not_a_level() {
    let sim = sim();
    let s = sim.speaker();
    for value in ["999", "-4", "loud", "", "1e2", "50 50"] {
        sim.state.lock().unwrap().force = Some((200, format!("<s:Envelope xmlns:s=\"x\"><s:Body><u:GetVolumeResponse xmlns:u=\"x\"><CurrentVolume>{value}</CurrentVolume></u:GetVolumeResponse></s:Body></s:Envelope>")));
        assert_eq!(volume::player(&s), Err(Error::Protocol), "{value:?}");
    }
    sim.state.lock().unwrap().force = Some((200, "not xml at all".into()));
    assert!(volume::player(&s).is_err() && topology::fetch(&s).is_err());
    sim.state.lock().unwrap().force = Some((200, "<s:Envelope xmlns:s=\"x\"><s:Body><u:GetZoneGroupStateResponse xmlns:u=\"x\"><ZoneGroupState>&lt;ZoneGroups&gt;&lt;</ZoneGroupState></u:GetZoneGroupStateResponse></s:Body></s:Envelope>".into()));
    assert_eq!(topology::fetch(&s), Err(Error::Description));
}
#[test]
fn a_hostile_name_in_the_household_is_cleaned() {
    let sim = sim();
    sim.state.lock().unwrap().topology = include_str!("fixtures/zone_group_state.xml").replace("Kitchen", "Kitchen&#x202E;&#x200B;\t&#xA;x");
    let t = topology::fetch(&sim.speaker()).unwrap();
    assert_eq!(t.group_of("RINCON_KITCHEN01400").unwrap().rooms(), ["Living Room", "Kitchen x"]);
}
