//! Volume of one player (RenderingControl) and of a whole group (GroupRenderingControl, sent to the coordinator). Sonos volume is a
//! whole number from 0 to 100; anything else a speaker says is an error, and anything out of range is not sent.
use crate::{description::{Service, Speaker}, http::Limits, soap, Error, Result};

/// A volume from 0 to 100.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Level(u8);
impl Level {
    pub fn new(percent: u8) -> Option<Self> { (percent <= 100).then_some(Self(percent)) }
    /// The level for a fraction from 0.0 to 1.0, rounded; `None` for NaN or a value outside the range.
    pub fn from_fraction(fraction: f64) -> Option<Self> { (0.0..=1.0).contains(&fraction).then(|| Self((fraction * 100.0).round() as u8)) }
    pub fn percent(self) -> u8 { self.0 }
    pub fn fraction(self) -> f64 { f64::from(self.0) / 100.0 }
}

fn number(reply: &soap::Reply, name: &str) -> Result<Level> {
    let text = reply.get(name).ok_or(Error::Protocol)?.trim();
    if text.is_empty() || text.len() > 3 || !text.bytes().all(|b| b.is_ascii_digit()) { return Err(Error::Protocol); }
    text.parse().ok().and_then(Level::new).ok_or(Error::Protocol)
}
fn flag(reply: &soap::Reply, name: &str) -> Result<bool> {
    match reply.get(name).ok_or(Error::Protocol)?.trim() { "1" => Ok(true), "0" => Ok(false), _ => Err(Error::Protocol) }
}
fn call(speaker: &Speaker, service: Option<&Service>, action: &str, args: &[(&str, &str)]) -> Result<soap::Reply> {
    let service = service.ok_or(Error::Description)?;
    soap::invoke(speaker.address, &service.control, &service.urn, action, args, &Limits::REPLY)
}

/// The volume of `speaker` itself.
pub fn player(speaker: &Speaker) -> Result<Level> { number(&call(speaker, speaker.services.rendering_control.as_ref(), "GetVolume", &[("InstanceID", "0"), ("Channel", "Master")])?, "CurrentVolume") }
pub fn set_player(speaker: &Speaker, level: Level) -> Result<()> {
    call(speaker, speaker.services.rendering_control.as_ref(), "SetVolume", &[("InstanceID", "0"), ("Channel", "Master"), ("DesiredVolume", &level.percent().to_string())]).map(|_| ())
}
pub fn player_muted(speaker: &Speaker) -> Result<bool> { flag(&call(speaker, speaker.services.rendering_control.as_ref(), "GetMute", &[("InstanceID", "0"), ("Channel", "Master")])?, "CurrentMute") }
pub fn set_player_muted(speaker: &Speaker, muted: bool) -> Result<()> {
    call(speaker, speaker.services.rendering_control.as_ref(), "SetMute", &[("InstanceID", "0"), ("Channel", "Master"), ("DesiredMute", if muted { "1" } else { "0" })]).map(|_| ())
}

/// The volume of the group `coordinator` coordinates. Sonos keeps the balance between the rooms of a group when it moves.
pub fn group(coordinator: &Speaker) -> Result<Level> { number(&call(coordinator, coordinator.services.group_rendering_control.as_ref(), "GetGroupVolume", &[("InstanceID", "0")])?, "CurrentVolume") }
pub fn set_group(coordinator: &Speaker, level: Level) -> Result<()> {
    call(coordinator, coordinator.services.group_rendering_control.as_ref(), "SetGroupVolume", &[("InstanceID", "0"), ("DesiredVolume", &level.percent().to_string())]).map(|_| ())
}
/// A step of the group volume, from -100 to 100; the speaker gives the new level.
pub fn step_group(coordinator: &Speaker, by: i8) -> Result<Level> {
    if !(-100..=100).contains(&by) { return Err(Error::Protocol); }
    number(&call(coordinator, coordinator.services.group_rendering_control.as_ref(), "SetRelativeGroupVolume", &[("InstanceID", "0"), ("Adjustment", &by.to_string())])?, "NewVolume")
}
pub fn group_muted(coordinator: &Speaker) -> Result<bool> { flag(&call(coordinator, coordinator.services.group_rendering_control.as_ref(), "GetGroupMute", &[("InstanceID", "0")])?, "CurrentMute") }
pub fn set_group_muted(coordinator: &Speaker, muted: bool) -> Result<()> {
    call(coordinator, coordinator.services.group_rendering_control.as_ref(), "SetGroupMute", &[("InstanceID", "0"), ("DesiredMute", if muted { "1" } else { "0" })]).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn levels() {
        assert_eq!(Level::new(100).unwrap().fraction(), 1.0);
        assert!(Level::new(101).is_none());
        assert_eq!(Level::from_fraction(0.555).unwrap().percent(), 56);
        assert!(Level::from_fraction(f64::NAN).is_none() && Level::from_fraction(1.1).is_none() && Level::from_fraction(-0.1).is_none());
    }
    #[test]
    fn numbers_from_a_speaker_are_checked() {
        let r = |v: &str| soap::Reply { values: vec![("CurrentVolume".into(), v.into())] };
        assert_eq!(number(&r(" 42 "), "CurrentVolume").unwrap().percent(), 42);
        for bad in ["", "101", "-1", "4.5", "1e2", "0x10", "٣", "9999999999999999999999"] { assert!(number(&r(bad), "CurrentVolume").is_err(), "{bad}"); }
        assert!(number(&r("5"), "Other").is_err());
    }
}
