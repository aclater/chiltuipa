//! The program's own settings, in `chiltuipa/config` in the config folder.
//! One `key = value` a line. Nothing here is written into Chilpa's settings.

use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// The line with the keys at the bottom.
    pub keyline: bool,
    /// Keep the music playing when the window closes (experimental, off unless asked for).
    pub background_player: bool,
}

impl Default for Config {
    fn default() -> Config {
        Config { keyline: true, background_player: false }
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
            if key.trim() == "keyline" {
                config.keyline = !matches!(value.trim(), "off" | "false" | "no" | "0");
            } else if key.trim() == "background_player" {
                config.background_player = matches!(value.trim(), "on" | "true" | "yes" | "1");
            }
        }
        config
    }

    pub fn write(&self) -> String {
        format!("keyline = {}\nbackground_player = {}\n", on(self.keyline), on(self.background_player))
    }

    pub fn save(&self) {
        let Some(path) = Self::path() else { return };
        if let Some(folder) = path.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let _ = std::fs::write(path, self.write());
    }
}

fn on(v: bool) -> &'static str {
    if v { "on" } else { "off" }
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
        assert_eq!(Config::parse(&Config { keyline: false, background_player: true }.write()), Config { keyline: false, background_player: true });
        assert!(!Config::parse("").background_player, "off unless asked for");
        assert!(Config::parse("background_player = on").background_player);
        assert!(!Config::parse("background_player = maybe").background_player);
    }
}
