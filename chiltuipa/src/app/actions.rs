//! What each action does, by the name the facade gives it: playback,
//! navigation, settings and the filter. These are the calls into
//! `chilpa-api`; the window's state is changed here and nowhere else except
//! in the list, command line and key modules that call `run`.
//!
//! Invariants: `run` is the only way an action is done, whether a key or a
//! command line asked for it; an action the console does not have leaves a
//! notice and changes nothing else; a locked volume is never written.

use super::{key_rows, route, App};
use chilpa_api::navigation::{Route, Screen};
use chilpa_api::Repeat;
use serde_json::Value;

impl App {
    /// Does an action by the name the facade gives it. `args` is what the
    /// command line adds, or null.
    pub fn run(&mut self, action: &str, args: &Value) {
        let argument = args["argument"].as_str();
        if let Some(step) = action.strip_prefix("list.") {
            return self.list(step);
        }
        match action {
            "commands.open" => self.open_command(""),
            "commands.refresh" => {}
            "search.next" => self.step_result(1),
            "search.previous" => self.step_result(-1),
            "playback.play" => {
                if self.now.paused {
                    self.api.set_paused(false);
                } else if !self.now.playing {
                    self.api.listen_command("play", "", "");
                }
            }
            "playback.pause" => {
                if self.now.playing && !self.now.paused {
                    self.api.set_paused(true);
                }
            }
            "playback.toggle" => self.api.set_paused(self.now.playing && !self.now.paused),
            "playback.seek" => {
                let from = if args["relative"] == true { self.api.now_playing().seconds } else { 0.0 };
                self.api.seek((from + args["value"].as_f64().unwrap_or(0.0)).max(0.0));
            }
            "playback.volume" => {
                let from = if args["relative"] == true { f64::from(self.volume.percent) } else { 0.0 };
                self.set_volume(from + args["value"].as_f64().unwrap_or(0.0));
            }
            "playback.volumeUp" => self.set_volume(f64::from(self.volume.percent) + 5.0),
            "playback.volumeDown" => self.set_volume(f64::from(self.volume.percent) - 5.0),
            "playback.mute" => {
                if self.volume.locked {
                    self.notice = self.volume.why.clone();
                } else {
                    self.api.set_player_muted(!self.volume.muted);
                    self.volume = self.api.player_volume();
                }
            }
            "playback.sleep" => {
                self.api.sleep_in_minutes(argument.and_then(|a| a.parse().ok()).unwrap_or(0));
                self.notice = self.api.sleep_left();
            }
            "playback.loop" => {}
            "playback.next" => self.api.next_track(),
            "playback.prev" => {
                let (device, exact) = self.api.chosen_output();
                self.api.back_pressed(&device, exact);
            }
            "playback.shuffle" => {
                self.api.set_shuffle(!self.shuffle);
                self.shuffle = self.api.shuffle();
            }
            "playback.repeat" => {
                self.api.set_repeat(match self.repeat {
                    Repeat::Off => Repeat::All,
                    Repeat::All => Repeat::One,
                    Repeat::One => Repeat::Off,
                });
                self.repeat = self.api.repeat();
            }
            "playback.favorite" => {
                self.like_playing_said();
            }
            "playback.seekForward" | "focus.seekForward" => self.nudge(5.0),
            "playback.seekBack" | "focus.seekBack" => self.nudge(-5.0),
            "focus.seekForwardLong" => self.nudge(10.0),
            "focus.seekBackLong" => self.nudge(-10.0),
            "settings.set" => {
                self.set(args["key"].as_str().unwrap_or_default(), argument.unwrap_or_default());
                // A setting may be the switch for ratings: read the marks and the switch again.
                self.marks = None;
            }
            "library.filter" => self.apply_filter(argument.unwrap_or_default()),
            "nav.go" => match argument.unwrap_or_default() {
                "album" => {
                    let id = self.api.now_playing().album_id;
                    self.go(route(Screen::Album, id, ""));
                }
                "artist" => self.go(route(Screen::Artist, 0, &self.now.artist.clone())),
                "settings" => self.open_settings(),
                _ => self.go(Route::of(Screen::Albums)),
            },
            "nav.back" | "nav.forward" => {
                self.leave_page();
                self.queue = None;
                if action == "nav.back" { self.tabs.back() } else { self.tabs.forward() }
                self.load();
                self.announce_tab();
            }
            "nav.search" => match argument {
                Some(text) => {
                    let target = args["target"].as_str().filter(|t| !t.is_empty()).unwrap_or("all");
                    self.go(route(Screen::Search, 0, &format!("{target} {text}")));
                }
                None => self.open_command("search "),
            },
            "nav.settings" => self.open_settings(),
            "nav.newTab" => {
                self.leave_page();
                self.tabs.open(Route::of(Screen::Albums));
                self.load();
                self.announce_tab();
            }
            "nav.closeTab" => {
                self.leave_page();
                let at = self.tabs.active();
                self.tabs.close(at);
                self.load();
                self.announce_tab();
            }
            "nav.nextTab" | "nav.previousTab" => {
                self.leave_page();
                self.queue = None;
                self.tabs.step(if action == "nav.nextTab" { 1 } else { -1 });
                self.load();
                self.announce_tab();
            }
            "queue.next" | "queue.previous" => {
                self.api.listen_command(if action == "queue.next" { "next" } else { "previous" }, "", "");
                self.read_queue();
            }
            "nav.quit" => self.quit = true,
            "ui.queue" => {
                let target = args["target"].as_str().unwrap_or_default().to_string();
                match argument {
                    Some("clear") => self.api.listen_command("clear", &target, ""),
                    Some(save) if save.starts_with("save ") => {
                        let name = save[5..].trim().trim_matches(['"', '\'']).to_string();
                        self.api.listen_command("saveNamed", &target, &name);
                    }
                    None if self.queue.is_some() => {
                        self.queue = None;
                        return;
                    }
                    _ => {}
                }
                self.read_queue();
            }
            "ui.lyrics" => self.lyrics = !self.lyrics,
            "ui.focusMode" => {
                self.leave_page();
                self.immersive = !self.immersive;
            }
            "ui.showShortcuts" => self.show_keys(),
            "ui.escape" => {
                if self.menu.take().is_none() && self.sheet.take().is_none() {
                    if self.immersive { self.immersive = false } else { self.queue = None }
                }
            }
            other => self.notice = format!("{} is not in the console version", self.action_label(other)),
        }
    }

    fn action_label(&mut self, id: &str) -> String {
        key_rows(&self.api.keys_json()).into_iter().find(|row| row.id == id).map_or_else(|| id.to_string(), |row| row.label)
    }

    fn nudge(&mut self, by: f64) {
        let (at, end) = { let now = self.api.now_playing(); (now.seconds, now.total_seconds) };
        if end > 0.0 {
            self.api.seek((at + by).clamp(0.0, end));
        }
    }

    fn set_volume(&mut self, percent: f64) {
        if self.volume.locked {
            self.notice = self.volume.why.clone();
            return;
        }
        self.api.set_player_volume(percent.clamp(0.0, 100.0) as u8);
        self.volume = self.api.player_volume();
    }

    /// `:set`, which the facade checks and leaves to the frontend. Most keys
    /// go to `adjust`; the engine's own have a method each, and which is
    /// which is only written in the desktop's `settings_page.rs`.
    pub(super) fn set(&mut self, key: &str, value: &str) {
        let (api, on) = (&mut self.api, value == "true");
        match key {
            "audio.backend" => {
                if let Some(first) = api.stack_outputs(value).into_iter().next() {
                    api.use_output_as_chosen(&first.id);
                }
            }
            "audio.device" => api.use_output_as_chosen(value),
            "audio.alsaPlugin" => api.set_alsa_plugin(value),
            "audio.dsdMode" => api.set_dsd_mode(value),
            "audio.exclusive" => api.set_exclusive(on),
            "audio.reserve" => api.set_reserving(on),
            "audio.forceRate" => api.set_forcing_rate(on),
            "playback.gapless" => api.set_gapless(on),
            "playback.normalize" => api.set_normalize(on),
            "playback.keepQueue" => api.set_keep_queue(on),
            _ if key.starts_with("appearance.") => api.remember_preference(key, value),
            _ => {
                if !api.adjust(key, value) {
                    self.notice = format!("{key} cannot be changed from the console version");
                }
            }
        }
        self.outputs_seen = u64::MAX;
        self.volume_seen = u64::MAX;
    }

    fn apply_filter(&mut self, text: &str) {
        let named = self.api.query_with_names(text);
        match chilpa_api::library_query::read(&named) {
            Err(why) => self.notice = why,
            Ok(query) => {
                self.filter.query = query;
                self.filter_text = text.trim().to_string();
                self.pages.clear();
                self.go(Route::of(Screen::Albums));
                self.load();
            }
        }
    }
}
