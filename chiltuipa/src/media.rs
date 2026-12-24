//! The desktop's media controls under this program's own name.
//!
//! The facade starts Chilpa's own MPRIS server inside `start_services`, and that one is called
//! "Chilpa" on the lock screen. This program starts the rest of the services itself and puts
//! `chilpa-media` on the bus as `chiltuipa`, with the desktop entry of its own.

use crate::app::{App, Playing};
use chilpa_media::{Command, Handle, Identity, Status, Track};
use serde_json::{json, Value};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

/// The last part of the bus name: `org.mpris.MediaPlayer2.chiltuipa`.
pub const BUS_NAME: &str = "chiltuipa";
/// What the lock screen and the media widget call the program.
pub const IDENTITY: &str = "chiltuipa";
/// The desktop file the shell reads the icon from, without `.desktop`.
pub const DESKTOP_ENTRY: &str = "io.github.aclater.Chiltuipa";

/// The server, what it was last told and what the desktop asked for since.
pub struct Media {
    handle: Handle,
    asked: Receiver<Command>,
    told: Option<(Track, Status, f64)>,
}

/// Who this program is to the desktop.
pub fn identity() -> Identity {
    Identity { name: BUS_NAME.into(), identity: IDENTITY.into(), desktop_entry: DESKTOP_ENTRY.into() }
}

/// Puts the program on the desktop's media controls. `None` where there are none.
pub fn start() -> Option<Media> {
    let (tell, asked) = channel();
    let handle = chilpa_media::start(identity(), move |command| {
        let _ = tell.send(command);
    })?;
    Some(Media { handle, asked, told: None })
}

/// The key action a command of the desktop stands for, with its arguments. The same ones the keys run.
pub fn action(command: &Command) -> (&'static str, Value) {
    match command {
        Command::Play => ("playback.play", json!({})),
        Command::Pause | Command::Stop => ("playback.pause", json!({})),
        Command::PlayPause => ("playback.toggle", json!({})),
        Command::Next => ("playback.next", json!({})),
        Command::Previous => ("playback.prev", json!({})),
        Command::SeekBy(us) => ("playback.seek", json!({"relative": true, "value": *us as f64 / 1e6})),
        Command::SetPosition(us) => ("playback.seek", json!({"value": *us as f64 / 1e6})),
        Command::SetVolume(v) => ("playback.volume", json!({"value": (v.clamp(0.0, 1.0) * 100.0).round()})),
    }
}

/// What plays, as the desktop shows it.
pub fn track(now: &Playing) -> Track {
    Track {
        title: now.title.clone(),
        artist: now.artist.clone(),
        album: now.album.clone(),
        length: (now.total > 0.0).then(|| Duration::from_secs_f64(now.total)),
        art_url: (!now.artwork.is_empty()).then(|| format!("file://{}", now.artwork)),
    }
}

/// Whether it plays.
pub fn status(now: &Playing) -> Status {
    match (now.playing, now.paused) {
        (true, false) => Status::Playing,
        (true, true) => Status::Paused,
        _ if !now.path.is_empty() => Status::Paused,
        _ => Status::Stopped,
    }
}

impl App {
    /// Does what the desktop asked and tells it what changed. Called on each tick.
    pub(crate) fn sync_media(&mut self) {
        let Some(mut media) = self.media.take() else { return };
        while let Ok(command) = media.asked.try_recv() {
            let (name, args) = action(&command);
            self.run(name, &args);
        }
        let now = (track(&self.now), status(&self.now), f64::from(self.volume.percent) / 100.0);
        let before = media.told.as_ref();
        if before.map(|t| &t.0) != Some(&now.0) {
            media.handle.set_track(&now.0);
        }
        if before.map(|t| t.1) != Some(now.1) {
            media.handle.set_status(now.1, Some(Duration::from_secs_f64(self.now.seconds.max(0.0))));
        }
        if before.map(|t| t.2) != Some(now.2) {
            media.handle.set_volume(now.2);
        }
        media.told = Some(now);
        self.media = Some(media);
    }
}
