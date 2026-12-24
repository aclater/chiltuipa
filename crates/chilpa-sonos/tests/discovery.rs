//! Discovery and description against the simulated speaker on the loopback address: found by name, and the limits hold when it misbehaves.
mod common;
use chilpa_sonos::{description, http::{self, Limits}, ssdp::{self, Search}, Error};
use common::{Mode, Sim};
use std::{sync::atomic::AtomicBool, time::{Duration, Instant}};

fn quick() -> Limits { Limits { deadline: Duration::from_millis(400), head: 4096, body: 64 * 1024 } }
fn find(sim: &Sim) -> Vec<ssdp::Announcement> {
    let mut search = Search::at(sim.ssdp, Duration::from_secs(3));
    search.limit = 1;
    ssdp::search(&search, &AtomicBool::new(true)).unwrap()
}

#[test]
fn a_speaker_is_found_and_described() {
    let sim = Sim::start("RINCON_AAAA01400", "Kitchen");
    let found = find(&sim);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].household.as_deref(), Some("Sonos_test"));
    let speaker = description::fetch(&found[0]).unwrap();
    assert_eq!((speaker.uuid.as_str(), speaker.room.as_str()), ("RINCON_AAAA01400", "Kitchen"));
    assert_eq!(speaker.device().id, "uuid:RINCON_AAAA01400");
}
#[test]
fn a_location_that_is_not_the_sender_is_dropped() {
    let sim = Sim::start("RINCON_AAAA01400", "Kitchen");
    *sim.claim.lock().unwrap() = Some("http://10.9.9.9:1400/xml/device_description.xml".into());
    let mut search = Search::at(sim.ssdp, Duration::from_millis(400));
    search.limit = 1;
    assert!(ssdp::search(&search, &AtomicBool::new(true)).unwrap().is_empty());
}
#[test]
fn a_description_of_another_speaker_is_refused() {
    let sim = Sim::start("RINCON_AAAA01400", "Kitchen");
    let found = find(&sim);
    *sim.description.lock().unwrap() = common::FIXTURE.replace("Living Room", "Imposter");
    assert_eq!(description::fetch(&found[0]), Err(Error::Description));
}
#[test]
fn a_cleared_flag_ends_the_search() {
    let sim = Sim::start("RINCON_AAAA01400", "Kitchen");
    let started = Instant::now();
    assert!(ssdp::search(&Search::at(sim.ssdp, Duration::from_secs(30)), &AtomicBool::new(false)).unwrap().is_empty());
    assert!(started.elapsed() < Duration::from_secs(5));
}
#[test]
fn a_chunked_answer_is_read() {
    let sim = Sim::start("RINCON_AAAA01400", "Kitchen");
    sim.mode(Mode::Chunked);
    let r = http::call(sim.http, "GET", "/xml/device_description.xml", &[], b"", &Limits::REPLY).unwrap();
    assert_eq!(r.status, 200);
    assert!(description::parse(&r.body, sim.http, "x").is_ok());
}
#[test]
fn a_speaker_that_does_not_answer_costs_the_deadline_and_no_more() {
    let sim = Sim::start("RINCON_AAAA01400", "Kitchen");
    sim.mode(Mode::Silent);
    let started = Instant::now();
    assert_eq!(http::call(sim.http, "GET", "/x", &[], b"", &quick()), Err(Error::Network));
    assert!(started.elapsed() < Duration::from_secs(3));
}
#[test]
fn a_slow_speaker_hits_the_deadline_for_the_whole_call() {
    let sim = Sim::start("RINCON_AAAA01400", "Kitchen");
    sim.mode(Mode::Drip);
    let started = Instant::now();
    assert_eq!(http::call(sim.http, "GET", "/x", &[], b"", &quick()), Err(Error::Network));
    assert!(started.elapsed() < Duration::from_secs(3));
}
#[test]
fn too_much_is_refused() {
    let sim = Sim::start("RINCON_AAAA01400", "Kitchen");
    sim.mode(Mode::HugeLength);
    assert_eq!(http::call(sim.http, "GET", "/x", &[], b"", &quick()), Err(Error::TooLarge));
    sim.mode(Mode::Endless);
    assert_eq!(http::call(sim.http, "GET", "/x", &[], b"", &quick()), Err(Error::TooLarge));
}
#[test]
fn garbage_is_a_protocol_error() {
    let sim = Sim::start("RINCON_AAAA01400", "Kitchen");
    sim.mode(Mode::Garbage);
    assert_eq!(http::call(sim.http, "GET", "/x", &[], b"", &quick()), Err(Error::Protocol));
}
#[test]
fn nothing_listening_is_a_network_error() {
    let addr = { let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); l.local_addr().unwrap() };
    assert_eq!(http::call(addr, "GET", "/x", &[], b"", &quick()), Err(Error::Network));
}
#[test]
fn a_request_cannot_be_built_from_hostile_parts() {
    let addr = "127.0.0.1:9".parse().unwrap();
    assert_eq!(http::call(addr, "GET", "/a\r\nX: y", &[], b"", &quick()), Err(Error::Protocol));
    assert_eq!(http::call(addr, "GET", "/a", &[("X", "y\r\nZ: 1")], b"", &quick()), Err(Error::Protocol));
    assert_eq!(http::call(addr, "GE T", "/a", &[], b"", &quick()), Err(Error::Protocol));
}
