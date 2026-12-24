//! Draws the music servers page and reads its keys. What the page means is in
//! `chilpa-serverlist`; this only puts it in cells.
//!
//! Invariants: the terminal cursor sits on the selected row or in the field
//! being typed in (a screen reader follows it); every text comes through the
//! caller's `fit`, which strips control characters; a password is drawn as
//! dots only; the meaning of a row never rests on colour alone (the marks
//! are words).

use chilpa_serverlist::{Input, Mode, Model};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line as Text, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;
use unicode_width::UnicodeWidthStr;

/// The three looks the page uses.
pub struct Looks {
    pub accent: Style,
    pub dim: Style,
    pub chosen: Style,
}

/// A terminal key as the page's input; `None` for a key it does not use.
pub fn input(event: KeyEvent) -> Option<Input> {
    if event.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) {
        return None;
    }
    Some(match event.code {
        KeyCode::Up => Input::Up,
        KeyCode::Down => Input::Down,
        KeyCode::Tab => Input::Tab,
        KeyCode::Enter => Input::Enter,
        KeyCode::Esc => Input::Esc,
        KeyCode::Backspace => Input::Backspace,
        KeyCode::Char(c) => Input::Char(c),
        _ => return None,
    })
}

fn field(label: &str, text: &str, room: usize, fit: fn(&str, usize) -> String) -> (String, u16) {
    let shown = fit(text, room.saturating_sub(label.width() + 2));
    (format!(" {label} {shown}"), (label.width() + 2 + shown.width()) as u16)
}

/// Draws the page in `area`: the title and keys, then the list or the step being taken, then what was said last.
pub fn draw(frame: &mut Frame, area: Rect, model: &Model, looks: &Looks, fit: fn(&str, usize) -> String) {
    let width = usize::from(area.width);
    let notice = fit(&model.notice, width.saturating_sub(1)).trim_end().to_string();
    let [head, body, said] = Layout::vertical([Constraint::Length(2), Constraint::Min(1), Constraint::Length(u16::from(!notice.is_empty()))]).areas(area);
    let keys = fit(&model.keys(), width.saturating_sub(1));
    frame.render_widget(Paragraph::new(vec![Text::styled(format!(" {}", chilpa_i18n::t("Music servers")), looks.accent), Text::styled(format!(" {keys}"), looks.dim)]), head);
    let mut lines: Vec<Text> = Vec::new();
    let mut cursor = None;
    let step = &model.step;
    match model.mode() {
        Mode::List | Mode::Kind | Mode::Remove(..) => {
            if let Mode::Remove(_, text) = model.mode() {
                lines.extend(wrap(text, width.saturating_sub(2)).into_iter().map(|l| Text::styled(format!(" {l}"), looks.accent)));
            }
            if model.rows.is_empty() {
                lines.push(Text::styled(format!(" {}", chilpa_i18n::t("No servers yet. Press a to add one.")), looks.dim));
            }
            let visible = (usize::from(body.height).saturating_sub(lines.len()) / 3).max(1);
            let first = (model.at + 1).saturating_sub(visible);
            for (i, row) in model.rows.iter().enumerate().skip(first) {
                let selected = i == model.at;
                let style = if selected { looks.chosen } else { Style::new() };
                let marks = fit(&row.marks, width / 3);
                let room = width.saturating_sub(3 + marks.width() + 2);
                if selected {
                    cursor = Some((2, lines.len() as u16));
                }
                lines.push(Text::from(vec![Span::styled(if selected { "> " } else { "  " }, style), Span::styled(fit(&row.name, room), style), Span::styled(format!("  {marks}"), if selected { looks.chosen } else { looks.dim })]));
                lines.extend(wrap(&fit(&row.text, 1000), width.saturating_sub(5)).into_iter().map(|l| Text::styled(format!("    {l}"), looks.dim)));
            }
        }
        Mode::Setup => {
            if !step.error.is_empty() {
                lines.push(Text::styled(format!(" {}", fit(&step.error, width.saturating_sub(2))), looks.accent));
            }
            if step.busy {
                lines.push(Text::styled(format!(" {}", chilpa_i18n::t("Working…")), looks.dim));
            }
            match step.name.as_str() {
                "address" => {
                    let (text, x) = field(&chilpa_i18n::t("Address of the server:"), &model.field, width, fit);
                    cursor = Some((x, lines.len() as u16));
                    lines.push(Text::raw(text));
                }
                "signin" => {
                    let (text, x) = field(&chilpa_i18n::t("User:"), &model.user, width, fit);
                    if model.focus == 0 {
                        cursor = Some((x, lines.len() as u16));
                    }
                    lines.push(Text::raw(text));
                    let dots = "•".repeat(model.secret_len());
                    let (text, x) = field(&chilpa_i18n::t("Password:"), &dots, width, fit);
                    if model.focus == 1 {
                        cursor = Some((x, lines.len() as u16));
                    }
                    lines.push(Text::raw(text));
                    if step.api_key {
                        let mark = if model.as_key { chilpa_i18n::t("yes") } else { chilpa_i18n::t("no") };
                        if model.focus == 2 {
                            cursor = Some((1, lines.len() as u16));
                        }
                        lines.push(Text::raw(format!(" {} [{mark}]", chilpa_i18n::t("The password is an API key (Space turns it on):"))));
                    }
                }
                "password" => lines.push(Text::raw(format!(" {}", chilpa_i18n::t("This server reads only the password itself. Send it, on this network only?")))),
                "code" => {
                    lines.push(Text::raw(format!(" {} {}", chilpa_i18n::t("Code:"), fit(&step.code, 16))));
                    lines.push(Text::raw(format!(" {} {}", chilpa_i18n::t("Enter it at:"), fit(&step.link, width.saturating_sub(16)))));
                }
                "servers" | "libraries" => {
                    for (i, (_, name, detail)) in step.choices.iter().enumerate() {
                        let on = model.picked.get(i).copied().unwrap_or(false);
                        let box_ = if step.name == "libraries" { if on { "[x] " } else { "[ ] " } } else { "" };
                        let selected = i == model.at;
                        if selected {
                            cursor = Some((2, lines.len() as u16));
                        }
                        let style = if selected { looks.chosen } else { Style::new() };
                        lines.push(Text::styled(format!("{}{box_}{} {}", if selected { "> " } else { "  " }, fit(name, width.saturating_sub(10)), fit(detail, 20)), style));
                    }
                }
                _ => {}
            }
        }
    }
    frame.render_widget(Paragraph::new(lines), body);
    if let Some((x, y)) = cursor {
        frame.set_cursor_position((body.x + x, body.y + y));
    }
    frame.render_widget(Text::styled(format!(" {notice}"), looks.accent), said);
}

/// A text broken at spaces into lines of at most `width` cells, so a question is never cut.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if line.width() + 1 + word.width() <= width => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}
