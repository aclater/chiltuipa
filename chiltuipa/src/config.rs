//! The program's own settings, in `chiltuipa/config` in the config folder.
//! One `key = value` a line. Nothing here is written into Chilpa's settings.

use chilpa_home::Start;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// The line with the keys at the bottom.
    pub keyline: bool,
    /// The page that opens first: the home page, or the albums.
    pub start: Start,
}

impl Default for Config {
    fn default() -> Config {
        Config { keyline: true, start: Start::Home }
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
            match key.trim() {
                "keyline" => config.keyline = !matches!(value.trim(), "off" | "false" | "no" | "0"),
                // "left" (the page you left) is a later slice and is read as home.
                "start" => config.start = Start::parse(value).filter(|s| *s == Start::Albums).unwrap_or_default(),
                _ => {}
            }
        }
        config
    }

    pub fn write(&self) -> String {
        format!("keyline = {}\nstart = {}\n", if self.keyline { "on" } else { "off" }, self.start.name())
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
        assert_eq!(Config::parse(&Config { keyline: false, start: Start::Albums }.write()), Config { keyline: false, start: Start::Albums });
    }

    #[test]
    fn the_first_page_is_home_unless_albums_was_chosen() {
        assert_eq!(Config::parse("").start, Start::Home);
        assert_eq!(Config::parse("start = albums\n").start, Start::Albums);
        for other in ["start = left", "start = nonsense", "start =", "start = Home"] {
            assert_eq!(Config::parse(other).start, Start::Home, "{other}");
        }
    }
}
