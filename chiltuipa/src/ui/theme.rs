//! The themes (#25): the terminal's own colors (the default), dark, light, high contrast, and none.
//!
//! The own palettes use only the levels 0, 95, 135, 175, 215 and 255 of the 6x6x6 color cube, so a
//! 256-color terminal shows exactly the colors a true-color one does and the contrast measured in the
//! tests is the contrast on the screen. A theme never carries a meaning alone: every state also has a
//! sign or a word in the drawing, and `none` (also forced by `NO_COLOR`) uses bold, dim and reverse only.
//! Not measured: the `terminal` theme (its 16 colors are the terminal's to choose) and the `dim`, `good`,
//! `changed` and `bad` styles on the chosen row, which the own themes draw in the accent and background only.

use super::{cube, Look};
use crate::cells::Depth;
use ratatui::style::{Color, Modifier, Style};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Theme {
    /// No background, the terminal's own 16 colors.
    #[default]
    Terminal,
    Dark,
    Light,
    HighContrast,
    /// Bold, dim and reverse only.
    None,
}

pub const ALL: [Theme; 5] = [Theme::Terminal, Theme::Dark, Theme::Light, Theme::HighContrast, Theme::None];

impl Theme {
    pub fn name(self) -> &'static str {
        match self {
            Theme::Terminal => "terminal",
            Theme::Dark => "dark",
            Theme::Light => "light",
            Theme::HighContrast => "high-contrast",
            Theme::None => "none",
        }
    }

    pub fn parse(word: &str) -> Option<Theme> {
        ALL.into_iter().find(|t| t.name() == word.trim())
    }

    /// What is drawn: no color at all when the terminal has none or `NO_COLOR` is set.
    pub fn shown(self, depth: Option<Depth>) -> Theme {
        if depth.is_none() { Theme::None } else { self }
    }
}

type Rgb = [u8; 3];

/// The colors of a theme with a background of its own.
pub struct Palette {
    pub back: Rgb,
    pub text: Rgb,
    pub dim: Rgb,
    pub accent: Rgb,
    pub good: Rgb,
    pub changed: Rgb,
    pub bad: Rgb,
}

pub fn palette(theme: Theme) -> Option<Palette> {
    Some(match theme {
        Theme::Dark => Palette { back: [0, 0, 0], text: [215, 215, 215], dim: [135, 135, 135], accent: [95, 175, 255], good: [135, 215, 135], changed: [255, 215, 95], bad: [255, 135, 135] },
        Theme::Light => Palette { back: [255, 255, 255], text: [0, 0, 0], dim: [95, 95, 95], accent: [0, 95, 175], good: [0, 95, 0], changed: [135, 95, 0], bad: [175, 0, 0] },
        Theme::HighContrast => Palette { back: [0, 0, 0], text: [255, 255, 255], dim: [215, 215, 215], accent: [255, 255, 0], good: [135, 255, 135], changed: [255, 175, 0], bad: [255, 135, 135] },
        Theme::Terminal | Theme::None => return None,
    })
}

/// The pairs of text and background that are drawn, with the ratio each must reach.
pub fn pairs(theme: Theme) -> Vec<(Rgb, Rgb, f64)> {
    let Some(p) = palette(theme) else { return Vec::new() };
    let need = if theme == Theme::HighContrast { 7.0 } else { 4.5 };
    let mut pairs: Vec<_> = [p.text, p.dim, p.accent, p.good, p.changed, p.bad].into_iter().map(|c| (c, p.back, need)).collect();
    // The chosen row: the background color of the text, on the accent.
    pairs.push((p.back, p.accent, need));
    pairs
}

fn linear(v: u8) -> f64 {
    let s = f64::from(v) / 255.0;
    if s <= 0.039_28 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
}

/// The WCAG relative luminance.
pub fn luminance([r, g, b]: Rgb) -> f64 {
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

/// The WCAG contrast ratio, 1 to 21.
pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// The paint of the whole window, where the theme has a background.
pub fn base(theme: Theme, depth: Option<Depth>) -> Option<Style> {
    let p = palette(theme.shown(depth))?;
    Some(Style::new().bg(color(p.back, depth?)).fg(color(p.text, depth?)))
}

pub(super) fn color([r, g, b]: Rgb, depth: Depth) -> Color {
    match depth {
        Depth::True => Color::Rgb(r, g, b),
        Depth::Indexed => Color::Indexed(16 + 36 * cube(r) + 6 * cube(g) + cube(b)),
    }
}

pub(super) fn look(theme: Theme, depth: Option<Depth>) -> Look {
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let (Some(p), Some(depth)) = (palette(theme.shown(depth)), depth) else {
        return match theme.shown(depth) {
            Theme::Terminal => Look { accent: Style::new().fg(Color::Cyan), dim: Style::new().add_modifier(Modifier::DIM), chosen: Style::new().add_modifier(Modifier::REVERSED), good: Style::new().fg(Color::Green), changed: Style::new().fg(Color::Yellow), bad: Style::new().fg(Color::Red) },
            _ => Look { accent: bold, dim: Style::new().add_modifier(Modifier::DIM), chosen: Style::new().add_modifier(Modifier::REVERSED), good: bold, changed: Style::new(), bad: bold },
        };
    };
    let fg = |c| Style::new().fg(color(c, depth));
    let strong = if theme == Theme::HighContrast { bold } else { Style::new() };
    Look {
        accent: fg(p.accent).patch(strong),
        dim: fg(p.dim),
        chosen: Style::new().bg(color(p.accent, depth)).fg(color(p.back, depth)).patch(strong),
        good: fg(p.good).patch(strong),
        changed: fg(p.changed).patch(strong),
        bad: fg(p.bad).patch(strong),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ratio_is_the_one_wcag_gives() {
        assert!((contrast([0, 0, 0], [255, 255, 255]) - 21.0).abs() < 1e-9);
        assert!((contrast([119, 119, 119], [255, 255, 255]) - 4.48).abs() < 0.01);
    }

    #[test]
    fn every_pair_of_the_own_themes_reaches_its_ratio_at_both_color_depths() {
        for theme in ALL {
            for (text, back, need) in pairs(theme) {
                let seen = |c: Rgb| -> Rgb {
                    let level = |v| [0u8, 95, 135, 175, 215, 255][usize::from(cube(v))];
                    [level(c[0]), level(c[1]), level(c[2])]
                };
                assert_eq!(seen(text), text, "{theme:?} {text:?} is not a color of the 256 cube");
                assert_eq!(seen(back), back);
                let got = contrast(text, back);
                assert!(got >= need, "{theme:?}: {text:?} on {back:?} is {got:.2}, needs {need}");
            }
        }
        assert!(!pairs(Theme::HighContrast).is_empty() && !pairs(Theme::Dark).is_empty() && !pairs(Theme::Light).is_empty());
    }

    #[test]
    fn names_round_trip_and_no_color_wins() {
        for theme in ALL {
            assert_eq!(Theme::parse(theme.name()), Some(theme));
        }
        assert_eq!(Theme::parse("pink"), None);
        assert_eq!(Theme::Dark.shown(None), Theme::None, "NO_COLOR or a terminal without color");
        assert!(base(Theme::Dark, None).is_none() && base(Theme::Terminal, Some(Depth::True)).is_none());
        assert!(base(Theme::Light, Some(Depth::Indexed)).is_some());
    }

    #[test]
    fn the_terminal_theme_sets_no_background_and_none_sets_no_color() {
        for depth in [Some(Depth::True), Some(Depth::Indexed)] {
            let l = look(Theme::Terminal, depth);
            for style in [l.accent, l.dim, l.chosen, l.good, l.changed, l.bad] {
                assert_eq!(style.bg, None);
            }
        }
        let l = look(Theme::None, Some(Depth::True));
        for style in [l.accent, l.dim, l.chosen, l.good, l.changed, l.bad] {
            assert!(style.fg.is_none() && style.bg.is_none());
        }
    }
}
