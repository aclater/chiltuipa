//! Rooms and groups. A Sonos household is a set of zone groups; each group has one coordinator that holds the queue and the clock, and
//! members that play in sync with it. A stereo pair or a surround set is one room made of several players. The state comes from any one
//! speaker of the household as an XML document inside a SOAP value, and is read here with limits.
use crate::{description::Speaker, soap, ssdp, text::{clean, identifier, NAME_CHARS}, Error, Result};
use std::net::SocketAddr;

/// The most groups, and the most members of one group, read from one state.
pub const MAX_GROUPS: usize = 128;
pub const MAX_MEMBERS: usize = 64;

/// One player of a group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub uuid: String,
    pub room: String,
    /// Where the player answers, when it says and says a plain address.
    pub address: Option<SocketAddr>,
    /// The channel map of a bonded player (`RINCON_A:LF,LF;RINCON_B:RF,RF`), cut short; empty for a player on its own.
    pub channel_map: String,
    /// Players of a bonded set that are not shown as a room of their own: the other half of a stereo pair, a sub, the rears.
    pub invisible: bool,
    /// Surround and sub players attached to this one.
    pub satellites: usize,
}
impl Member {
    /// This player is one half of a stereo pair: the map names a left and a right channel.
    pub fn stereo_pair(&self) -> bool { self.channel_map.contains("LF,LF") && self.channel_map.contains("RF,RF") }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub id: String,
    /// The `uuid` of the member that coordinates: the one to send transport and group volume to.
    pub coordinator: String,
    pub members: Vec<Member>,
}
impl Group {
    pub fn coordinator(&self) -> Option<&Member> { self.members.iter().find(|m| m.uuid == self.coordinator) }
    /// The rooms of the group as the owner sees them: one name for a bonded set, in the order the speaker gave.
    pub fn rooms(&self) -> Vec<&str> {
        let mut rooms: Vec<&str> = Vec::new();
        for m in self.members.iter().filter(|m| !m.invisible) { if !rooms.contains(&m.room.as_str()) { rooms.push(&m.room); } }
        rooms
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Topology { pub groups: Vec<Group> }
impl Topology {
    pub fn group_of(&self, uuid: &str) -> Option<&Group> { self.groups.iter().find(|g| g.members.iter().any(|m| m.uuid == uuid)) }
    /// A room by name, as a visible member.
    pub fn room(&self, name: &str) -> Option<(&Group, &Member)> {
        self.groups.iter().find_map(|g| g.members.iter().find(|m| !m.invisible && m.room == name).map(|m| (g, m)))
    }
}

/// Reads the `ZoneGroupState` document. A group with no members, no coordinator among its members or a bad identity is dropped, not
/// guessed at.
pub fn parse(xml: &str) -> Result<Topology> {
    let options = roxmltree::ParsingOptions { allow_dtd: false, nodes_limit: 50_000, ..Default::default() };
    let doc = roxmltree::Document::parse_with_options(xml, options).map_err(|_| Error::Description)?;
    let mut groups = Vec::new();
    for g in doc.descendants().filter(|n| n.is_element() && n.tag_name().name() == "ZoneGroup") {
        if groups.len() >= MAX_GROUPS { return Err(Error::TooLarge); }
        let Some(coordinator) = g.attribute("Coordinator").and_then(identifier) else { continue };
        let mut members = Vec::new();
        for m in g.children().filter(|n| n.is_element() && n.tag_name().name() == "ZoneGroupMember") {
            if members.len() >= MAX_MEMBERS { return Err(Error::TooLarge); }
            let Some(uuid) = m.attribute("UUID").and_then(identifier) else { continue };
            members.push(Member {
                uuid: uuid.to_string(), room: clean(m.attribute("ZoneName").unwrap_or(""), NAME_CHARS),
                address: m.attribute("Location").and_then(ssdp::parse_location).map(|(a, _)| a),
                channel_map: clean(m.attribute("ChannelMapSet").unwrap_or(""), 256),
                invisible: m.attribute("Invisible") == Some("1"),
                satellites: m.children().filter(|n| n.is_element() && n.tag_name().name() == "Satellite").count().min(MAX_MEMBERS),
            });
        }
        if members.iter().any(|m| m.uuid == coordinator) {
            groups.push(Group { id: clean(g.attribute("ID").unwrap_or(""), 96), coordinator: coordinator.to_string(), members });
        }
    }
    Ok(Topology { groups })
}

/// The household's groups, asked of `speaker`.
pub fn fetch(speaker: &Speaker) -> Result<Topology> {
    let service = speaker.services.zone_group_topology.as_ref().ok_or(Error::Description)?;
    let reply = soap::invoke(speaker.address, &service.control, &service.urn, "GetZoneGroupState", &[], &crate::http::Limits::REPLY)?;
    parse(reply.get("ZoneGroupState").ok_or(Error::Protocol)?)
}

/// Makes `speaker` join the group that `coordinator` (a `uuid`) coordinates. The speaker leaves any group it was in.
pub fn join(speaker: &Speaker, coordinator: &str) -> Result<()> {
    let coordinator = identifier(coordinator).ok_or(Error::Protocol)?;
    let service = speaker.services.av_transport.as_ref().ok_or(Error::Description)?;
    let uri = format!("x-rincon:{coordinator}");
    soap::invoke(speaker.address, &service.control, &service.urn, "SetAVTransportURI", &[("InstanceID", "0"), ("CurrentURI", &uri), ("CurrentURIMetaData", "")], &crate::http::Limits::REPLY).map(|_| ())
}
/// Takes `speaker` out of its group, into a group of its own.
pub fn leave(speaker: &Speaker) -> Result<()> {
    let service = speaker.services.av_transport.as_ref().ok_or(Error::Description)?;
    soap::invoke(speaker.address, &service.control, &service.urn, "BecomeCoordinatorOfStandaloneGroup", &[("InstanceID", "0")], &crate::http::Limits::REPLY).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    pub const STATE: &str = include_str!("../tests/fixtures/zone_group_state.xml");
    #[test]
    fn the_fixture_is_read() {
        let t = parse(STATE).unwrap();
        assert_eq!(t.groups.len(), 2);
        let party = t.group_of("RINCON_KITCHEN01400").unwrap();
        assert_eq!(party.coordinator, "RINCON_LIVING01400");
        assert_eq!(party.rooms(), ["Living Room", "Kitchen"]);
        assert_eq!(party.coordinator().unwrap().address, Some("192.168.1.20:1400".parse().unwrap()));
        let bed = t.room("Bedroom").unwrap();
        assert!(bed.1.stereo_pair() && bed.1.satellites == 0);
        assert_eq!(bed.0.members.len(), 2);
        assert_eq!(bed.0.rooms(), ["Bedroom"]);
        assert!(t.group_of("RINCON_NOBODY").is_none());
    }
    #[test]
    fn damaged_groups_are_dropped() {
        let t = parse(r#"<ZoneGroups><ZoneGroup Coordinator="RINCON_A"><ZoneGroupMember UUID="RINCON_B" ZoneName="x"/></ZoneGroup><ZoneGroup Coordinator="bad id"><ZoneGroupMember UUID="bad id"/></ZoneGroup></ZoneGroups>"#).unwrap();
        assert!(t.groups.is_empty());
        assert!(parse("<<<").is_err());
        assert!(parse("").is_err());
    }
    #[test]
    fn too_many_groups_are_refused() {
        let one = r#"<ZoneGroup Coordinator="RINCON_A"><ZoneGroupMember UUID="RINCON_A"/></ZoneGroup>"#;
        assert_eq!(parse(&format!("<ZoneGroups>{}</ZoneGroups>", one.repeat(MAX_GROUPS + 1))), Err(Error::TooLarge));
    }
}
