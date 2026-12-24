//! The program's own settings, in `chiltuipa/config` in the config folder.
//! One `key = value` a line. Nothing here is written into Chilpa's settings.

use crate::ui::theme::Theme;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// The line with the keys at the bottom.
    pub keyline: bool,
    /// The colors: terminal (the default), dark, light, high-contrast or none.
    pub theme: Theme,
}

impl Default for Config {
    fn default() -> Config {
        Config { keyline: true, theme: Theme::default() }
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
            if key.trim() == "theme" {
                config.theme = Theme::parse(value).unwrap_or_default();
            }
            if key.trim() == "keyline" {
                config.keyline = !matches!(value.trim(), "off" | "false" | "no" | "0");
            }
        }
        config
    }

    pub fn write(&self) -> String {
        format!("keyline = {}\ntheme = {}\n", if self.keyline { "on" } else { "off" }, self.theme.name())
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
    fn a_bad_theme_name_is_the_terminals_own() {
        assert_eq!(Config::parse("theme = dark\n").theme, Theme::Dark);
        assert_eq!(Config::parse("theme = pink\n").theme, Theme::Terminal);
        assert_eq!(Config::parse("").theme, Theme::Terminal);
    }

    #[test]
    fn the_line_is_on_unless_it_was_switched_off() {
        assert!(Config::parse("").keyline);
        assert!(Config::parse("keyline = on\n").keyline);
        assert!(!Config::parse("keyline = off\n").keyline);
        assert!(!Config::parse("# a comment\nkeyline=no").keyline);
        assert_eq!(Config::parse(&Config { keyline: false, theme: Theme::HighContrast }.write()), Config { keyline: false, theme: Theme::HighContrast });
    }
}
