//! Property tests: whatever bytes arrive from the network, the readers return an answer or an error and never panic, and what they keep is
//! within the limits. The same entry points are the fuzz targets.
mod common;
use chilpa_sonos::{description, http, soap, ssdp, text};
use proptest::prelude::*;

const PEER: std::net::IpAddr = std::net::IpAddr::V4(std::net::Ipv4Addr::new(127, 0, 0, 1));

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]
    #[test]
    fn ssdp_never_panics(bytes in proptest::collection::vec(any::<u8>(), 0..3000)) { let _ = ssdp::parse_reply(&bytes, PEER); }
    #[test]
    fn ssdp_text_never_panics(text in "\\PC{0,400}") { let _ = ssdp::parse_reply(text.as_bytes(), PEER); let _ = ssdp::parse_location(&text); }
    #[test]
    fn http_head_never_panics(bytes in proptest::collection::vec(any::<u8>(), 0..2000)) { let _ = http::parse_head(&bytes); }
    #[test]
    fn chunks_never_panic_and_stay_in_the_limit(bytes in proptest::collection::vec(any::<u8>(), 0..2000), limit in 0usize..4000) {
        if let Ok(Some(body)) = http::decode_chunked(&bytes, limit) { prop_assert!(body.len() <= limit); }
    }
    #[test]
    fn a_chunked_body_round_trips(parts in proptest::collection::vec(proptest::collection::vec(any::<u8>(), 1..50), 0..20)) {
        let mut raw = Vec::new();
        for p in &parts { raw.extend(format!("{:x}\r\n", p.len()).bytes()); raw.extend(p); raw.extend(b"\r\n"); }
        raw.extend(b"0\r\n\r\n");
        prop_assert_eq!(http::decode_chunked(&raw, 1 << 20).unwrap().unwrap(), parts.concat());
    }
    #[test]
    fn soap_replies_never_panic(bytes in proptest::collection::vec(any::<u8>(), 0..3000), status in 100u16..600) {
        let r = soap::reply(status, &bytes);
        if let Ok(r) = r { prop_assert!(r.values.len() <= soap::MAX_VALUES); }
    }
    #[test]
    fn descriptions_never_panic(bytes in proptest::collection::vec(any::<u8>(), 0..3000)) {
        let _ = description::parse(&bytes, "127.0.0.1:1400".parse().unwrap(), "http://127.0.0.1:1400/x");
    }
    /// The real description with a few bytes changed: the shape a damaged or tampered answer has.
    #[test]
    fn a_damaged_description_never_panics(edits in proptest::collection::vec((0usize..4000, any::<u8>()), 1..8)) {
        let mut bytes = common::FIXTURE.as_bytes().to_vec();
        for (at, b) in edits { let n = bytes.len(); bytes[at % n] = b; }
        if let Ok(s) = description::parse(&bytes, "127.0.0.1:1400".parse().unwrap(), "x") {
            prop_assert!(s.room.chars().count() <= text::NAME_CHARS && !s.room.chars().any(|c| c.is_control()));
            prop_assert!(s.services.av_transport.is_some() && s.services.rendering_control.is_some());
            for service in [&s.services.av_transport, &s.services.rendering_control].into_iter().flatten() { prop_assert!(ssdp::path_ok(&service.control)); }
        }
    }
    #[test]
    fn clean_text_is_short_and_printable(text in "\\PC{0,300}\\p{Cc}{0,5}\\PC{0,10}", max in 0usize..100) {
        let out = text::clean(&text, max);
        prop_assert!(out.chars().count() <= max);
        let bad = out.chars().any(|c| c.is_control() || ('\u{202a}'..='\u{202e}').contains(&c));
        prop_assert!(!bad);
        prop_assert_eq!(out.trim(), out.as_str());
    }
    #[test]
    fn requests_are_always_well_formed_xml(value in "\\PC{0,200}\\p{Cc}{0,3}") {
        let (body, _) = soap::request("urn:schemas-upnp-org:service:AVTransport:1", "SetAVTransportURI", &[("InstanceID", "0"), ("CurrentURI", &value)]).unwrap();
        let doc = roxmltree::Document::parse(&body).is_ok();
        prop_assert!(doc);
    }
    #[test]
    fn request_names_are_checked(name in "\\PC{0,20}") {
        if soap::request("urn:x:1", &name, &[]).is_ok() { prop_assert!(name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') && !name.is_empty()); }
    }
}


proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]
    #[test]
    fn the_household_never_panics(text in "\\PC{0,3000}") {
        if let Ok(t) = chilpa_sonos::topology::parse(&text) {
            prop_assert!(t.groups.len() <= chilpa_sonos::topology::MAX_GROUPS);
            for g in &t.groups { prop_assert!(g.coordinator().is_some() && g.members.len() <= chilpa_sonos::topology::MAX_MEMBERS); }
        }
    }
    #[test]
    fn a_damaged_household_never_panics(edits in proptest::collection::vec((0usize..1500, any::<u8>()), 1..8)) {
        let mut bytes = include_bytes!("fixtures/zone_group_state.xml").to_vec();
        for (at, b) in edits { let n = bytes.len(); bytes[at % n] = b; }
        if let Ok(text) = std::str::from_utf8(&bytes) {
            if let Ok(t) = chilpa_sonos::topology::parse(text) {
                for g in &t.groups { for m in &g.members { prop_assert!(!m.room.chars().any(|c| c.is_control())); } }
            }
        }
    }
    #[test]
    fn volume_levels(p in any::<u8>(), f in any::<f64>()) {
        if let Some(l) = chilpa_sonos::volume::Level::new(p) { prop_assert!(l.percent() <= 100 && (0.0..=1.0).contains(&l.fraction())); }
        if let Some(l) = chilpa_sonos::volume::Level::from_fraction(f) { prop_assert!(l.percent() <= 100); }
    }
}
