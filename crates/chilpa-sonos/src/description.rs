//! A speaker's device description: which room it is, what model, which software generation and where each of its services listens.
//! Read from the XML the speaker serves on its own address; every text is cleaned and cut, every service path checked, and nothing here
//! can name another host.
use crate::{http, ssdp::{self, Announcement}, text::{clean, identifier, NAME_CHARS}, Error, Result};
use std::net::SocketAddr;

/// The most services read from one description.
const MAX_SERVICES: usize = 128;

/// Which Sonos system a speaker runs. S1 speakers are older and take less (see `format`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Generation { S1, S2, Unknown }

/// One service of a speaker: its URN as the speaker names it and the path its commands go to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Service { pub urn: String, pub control: String }

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Services {
    pub av_transport: Option<Service>,
    pub rendering_control: Option<Service>,
    pub group_rendering_control: Option<Service>,
    pub queue: Option<Service>,
    pub zone_group_topology: Option<Service>,
    pub device_properties: Option<Service>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Speaker {
    /// `RINCON_` and the hardware address: the same in the topology, in `uuid:` form in the description.
    pub uuid: String,
    /// The room the speaker is in, as the owner named it.
    pub room: String,
    pub model: String,
    pub model_number: String,
    pub generation: Generation,
    pub software: String,
    pub address: SocketAddr,
    pub location: String,
    pub services: Services,
}

fn child<'a, 'i>(node: roxmltree::Node<'a, 'i>, name: &str) -> Option<roxmltree::Node<'a, 'i>> { node.children().find(|n| n.is_element() && n.tag_name().name() == name) }
fn child_text<'a>(node: roxmltree::Node<'a, '_>, name: &str) -> &'a str { child(node, name).and_then(|n| n.text()).unwrap_or("") }

/// The name of a service in its URN: `urn:schemas-upnp-org:service:AVTransport:1` is `AVTransport`.
fn service_name(urn: &str) -> Option<&str> { urn.split_once(":service:").and_then(|(_, rest)| rest.split(':').next()).filter(|n| !n.is_empty()) }

/// Reads the description a speaker at `address` served for `location`.
pub fn parse(xml: &[u8], address: SocketAddr, location: &str) -> Result<Speaker> {
    let text = std::str::from_utf8(xml).map_err(|_| Error::Description)?;
    let options = roxmltree::ParsingOptions { allow_dtd: false, nodes_limit: 20_000, ..Default::default() };
    let doc = roxmltree::Document::parse_with_options(text, options).map_err(|_| Error::Description)?;
    let device = child(doc.root_element(), "device").ok_or(Error::Description)?;
    if !child_text(device, "deviceType").contains(":device:ZonePlayer:") { return Err(Error::Description); }
    let uuid = identifier(child_text(device, "UDN").trim().strip_prefix("uuid:").unwrap_or("")).ok_or(Error::Description)?.to_string();
    let mut services = Services::default();
    for node in device.descendants().filter(|n| n.is_element() && n.tag_name().name() == "service").take(MAX_SERVICES) {
        let (urn, control) = (child_text(node, "serviceType").trim(), child_text(node, "controlURL").trim());
        if !ssdp::path_ok(control) || urn.len() > 128 || !urn.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b':' | b'-' | b'.' | b'_')) { continue; }
        let slot = match service_name(urn) {
            Some("AVTransport") => &mut services.av_transport,
            Some("RenderingControl") => &mut services.rendering_control,
            Some("GroupRenderingControl") => &mut services.group_rendering_control,
            Some("Queue") => &mut services.queue,
            Some("ZoneGroupTopology") => &mut services.zone_group_topology,
            Some("DeviceProperties") => &mut services.device_properties,
            _ => continue,
        };
        if slot.is_none() { *slot = Some(Service { urn: urn.to_string(), control: control.to_string() }); }
    }
    // A speaker that cannot play or be turned up is not one this crate can use.
    if services.av_transport.is_none() || services.rendering_control.is_none() { return Err(Error::Description); }
    let software = clean(child_text(device, "softwareVersion"), NAME_CHARS);
    let generation = match child_text(device, "swGen").trim() {
        "1" => Generation::S1,
        "2" => Generation::S2,
        _ => match software.split('.').next().and_then(|m| m.parse::<u32>().ok()) { Some(1..=11) => Generation::S1, Some(12..) => Generation::S2, _ => Generation::Unknown },
    };
    let model = clean(child_text(device, "modelName"), NAME_CHARS);
    let room = clean(child_text(device, "roomName"), NAME_CHARS);
    // Older descriptions have no roomName; the friendly name then reads "<ip> - <model>", which names no room.
    let room = if room.is_empty() { clean(child_text(device, "friendlyName"), NAME_CHARS) } else { room };
    Ok(Speaker { uuid, room, model, model_number: clean(child_text(device, "modelNumber"), NAME_CHARS), generation, software, address, location: location.to_string(), services })
}

/// Fetches and reads the description of `found`, with the limits of `http::Limits::REPLY`.
pub fn fetch(found: &Announcement) -> Result<Speaker> {
    let response = http::call(found.address, "GET", &found.path, &[], b"", &http::Limits::REPLY)?;
    if response.status != 200 { return Err(Error::Description); }
    let speaker = parse(&response.body, found.address, &found.location())?;
    // The description must be the speaker that announced itself.
    if speaker.uuid != found.uuid { return Err(Error::Description); }
    Ok(speaker)
}

impl Speaker {
    /// The speaker as a `chilpa-cast` device, with the same id (`uuid:RINCON_...`) the DLNA discovery of that crate gives it, so a
    /// speaker found both ways is one device.
    pub fn device(&self) -> chilpa_cast::Device {
        chilpa_cast::Device { id: format!("uuid:{}", self.uuid), name: self.room.clone(), model: self.model.clone(), kind: chilpa_cast::Kind::Dlna, address: self.address, description: self.location.clone() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ADDRESS: &str = "192.168.1.20:1400";
    fn fixture() -> &'static [u8] { include_bytes!("../tests/fixtures/device_description.xml") }
    #[test]
    fn the_fixture_is_read() {
        let s = parse(fixture(), ADDRESS.parse().unwrap(), "http://192.168.1.20:1400/xml/device_description.xml").unwrap();
        assert_eq!((s.uuid.as_str(), s.room.as_str(), s.model.as_str()), ("RINCON_000E58A1B2C301400", "Living Room", "Sonos One"));
        assert_eq!(s.generation, Generation::S2);
        assert_eq!(s.services.av_transport.as_ref().unwrap().control, "/MediaRenderer/AVTransport/Control");
        assert_eq!(s.services.group_rendering_control.as_ref().unwrap().urn, "urn:schemas-upnp-org:service:GroupRenderingControl:1");
        assert_eq!(s.services.queue.as_ref().unwrap().urn, "urn:schemas-sonos-com:service:Queue:1");
        let d = s.device();
        assert_eq!((d.id.as_str(), d.name.as_str()), ("uuid:RINCON_000E58A1B2C301400", "Living Room"));
    }
    #[test]
    fn other_devices_and_bad_xml_are_refused() {
        let a: SocketAddr = ADDRESS.parse().unwrap();
        let text = String::from_utf8(fixture().to_vec()).unwrap();
        for bad in [text.replace("ZonePlayer", "MediaRenderer"), text.replace("uuid:RINCON_000E58A1B2C301400", "uuid:"), "<root/>".into(), String::new(), "<?xml version=\"1.0\"?><!DOCTYPE x [<!ENTITY a \"b\">]><root/>".into(),
            text.replace("/MediaRenderer/AVTransport/Control", "http://evil/x")] {
            assert!(parse(bad.as_bytes(), a, "http://x/").is_err());
        }
    }
    #[test]
    fn names_are_cleaned() {
        let text = String::from_utf8(fixture().to_vec()).unwrap().replace("Living Room", "Den[31m&#x202E;&#x200B; x");
        let s = parse(text.as_bytes(), ADDRESS.parse().unwrap(), "http://x/").unwrap();
        assert!(!s.room.chars().any(|c| c.is_control() || c == '\u{202e}'), "{:?}", s.room);
    }
    #[test]
    fn the_generation_falls_back_to_the_software() {
        let text = String::from_utf8(fixture().to_vec()).unwrap();
        let old = text.replace("<swGen>2</swGen>", "").replace("<softwareVersion>16.1</softwareVersion>", "<softwareVersion>11.12.4</softwareVersion>");
        assert_eq!(parse(old.as_bytes(), ADDRESS.parse().unwrap(), "x").unwrap().generation, Generation::S1);
    }
}
