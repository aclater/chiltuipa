//! What the desktop's media controls are told and asked, with no bus.

use chilpa_media::{Command, Status};
use chiltuipa::app::Playing;
use chiltuipa::media::{action, identity, status, track, BUS_NAME, DESKTOP_ENTRY, IDENTITY};
use serde_json::json;

#[test]
fn the_desktop_sees_this_program_and_not_chilpa() {
    let who = identity();
    assert_eq!((who.name.as_str(), who.identity.as_str(), who.desktop_entry.as_str()), ("chiltuipa", "chiltuipa", "io.github.aclater.Chiltuipa"));
    for text in [BUS_NAME, IDENTITY, DESKTOP_ENTRY] {
        assert!(!text.to_lowercase().replace("chiltuipa", "").contains("chilpa"), "{text}");
    }
}

#[test]
fn commands_run_the_actions_of_the_keys() {
    assert_eq!(action(&Command::PlayPause), ("playback.toggle", json!({})));
    assert_eq!(action(&Command::Next).0, "playback.next");
    assert_eq!(action(&Command::Previous).0, "playback.prev");
    assert_eq!(action(&Command::Stop).0, "playback.pause");
    assert_eq!(action(&Command::SeekBy(-5_000_000)), ("playback.seek", json!({"relative": true, "value": -5.0})));
    assert_eq!(action(&Command::SetPosition(90_000_000)), ("playback.seek", json!({"value": 90.0})));
    assert_eq!(action(&Command::SetVolume(0.5)), ("playback.volume", json!({"value": 50.0})));
    assert_eq!(action(&Command::SetVolume(3.0)).1, json!({"value": 100.0}));
}

#[test]
fn what_plays_is_told_as_it_is_drawn() {
    let now = Playing { path: "/m/a.flac".into(), title: "T".into(), artist: "A".into(), album: "B".into(), artwork: "/c/x.jpg".into(), playing: true, total: 120.0, ..Playing::default() };
    let told = track(&now);
    assert_eq!((told.title.as_str(), told.artist.as_str(), told.album.as_str()), ("T", "A", "B"));
    assert_eq!(told.length, Some(std::time::Duration::from_secs(120)));
    assert_eq!(told.art_url.as_deref(), Some("file:///c/x.jpg"));
    assert_eq!(status(&now), Status::Playing);
    assert_eq!(status(&Playing { paused: true, ..now.clone() }), Status::Paused);
    assert_eq!(status(&Playing::default()), Status::Stopped);
    assert_eq!(track(&Playing::default()).art_url, None);
}
