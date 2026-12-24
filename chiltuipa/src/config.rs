//! The program's own settings, in `chiltuipa/config` in the config folder.
//! One `key = value` a line. Nothing here is written into Chilpa's settings.

use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// The line with the keys at the bottom.
    pub keyline: bool,
    /// Leave runs of silent filler tracks out of playback; off, as the disc is meant.
    pub skip_silent: bool,
}

impl Default for Config {
    fn default() -> Config {
        Config { keyline: true, skip_silent: false }
    }
}

impl Config {
    pub fn path() -> Option<PathBuf> {
        let base = crate::overlay::real_config_base().map(|p| p.to_path_buf()).or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()))
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
        Some(base.join("chiltuipa/config"))
    }

    pub fn load() -> Config {
        Self::path().and_then(|path| std::fs::read_to_string(path).ok()).map(|text| Self::parse(&text)).unwrap_or_default()
    }

    pub fn parse(text: &str) -> Config {
        let mut config = Config::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            let on = !matches!(value.trim(), "off" | "false" | "no" | "0");
            match key.trim() {
                "keyline" => config.keyline = on,
                "skip_silent" => config.skip_silent = matches!(value.trim().to_ascii_lowercase().as_str(), "on" | "true" | "yes" | "1"),
                _ => {}
            }
        }
        config
    }

    pub fn write(&self) -> String {
        let word = |on: bool| if on { "on" } else { "off" };
        format!("keyline = {}\nskip_silent = {}\n", word(self.keyline), word(self.skip_silent))
    }

    pub fn save(&self) {
        let Some(path) = Self::path() else { return };
        if let Some(folder) = path.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let _ = std::fs::write(path, self.write());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_is_on_unless_it_was_switched_off() {
        assert!(Config::parse("").keyline);
        assert!(Config::parse("keyline = on\n").keyline);
        assert!(!Config::parse("keyline = off\n").keyline);
        assert!(!Config::parse("# a comment\nkeyline=no").keyline);
        assert_eq!(Config::parse(&Config { keyline: false, skip_silent: true }.write()), Config { keyline: false, skip_silent: true });
    }

    #[test]
    fn silent_tracks_are_played_unless_asked_to_skip() {
        assert!(!Config::parse("").skip_silent);
        assert!(Config::parse("skip_silent = on").skip_silent);
        assert!(!Config::parse("skip_silent = off\nkeyline = on").skip_silent);
        for on in ["on", "ON", "true", "Yes", "1"] {
            assert_eq!(Config::parse(&format!("skip_silent = {on}")).skip_silent, true, "{on}");
        }
        // Anything else fails closed: a half-written or mistyped line does not skip.
        for off in ["", "Off", "OFF", "of", "onn", "garbage", "0", "false"] {
            assert_eq!(Config::parse(&format!("skip_silent = {off}")).skip_silent, false, "{off:?}");
        }
        assert_eq!(Config::parse("skip_silent =").skip_silent, false);
    }
}
