//! The lyrics of the playing song as rows `(key, text)` for a sheet.
//!
//! Why: Chilpa answers `lyrics_json()` with a status and, when found, a document of lines with
//! their times and layers (translation). This crate only reads that answer; it never fetches,
//! never touches the terminal and never trusts its shape. A missing or odd part is left out.
//!
//! Invariants: a heading row has an empty key and no `:` and no double space in its text (the
//! sheet draws those bold); every other row has a key that is not empty. The sung line is marked
//! with `>` in its key, so it is never told by colour alone.

use serde_json::Value;

/// A row of the page: `(key, text)`.
pub type Row = (String, String);

/// What the lyrics search is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    /// Nothing that could have lyrics plays.
    #[default]
    Idle,
    Searching,
    Failed,
    None,
    Found,
}

/// One line: its start in milliseconds when synced, its text and the translation if any.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Line {
    pub start_ms: Option<u64>,
    pub text: String,
    pub translation: Option<String>,
}

/// The whole answer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Page {
    pub status: Status,
    pub source: String,
    pub notice: String,
    pub revision: String,
    pub can_change_source: bool,
    pub synced: bool,
    pub lines: Vec<Line>,
}

/// An answer that is not JSON of the expected kind.
#[derive(Debug, PartialEq)]
pub enum Error {
    NotAnObject,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotAnObject => f.write_str(&chilpa_i18n::t("The lyrics answer could not be read")),
        }
    }
}

/// Reads the answer of `lyrics_json()`. The empty text is the idle page.
pub fn parse(said: &str) -> Result<Page, Error> {
    if said.trim().is_empty() {
        return Ok(Page::default());
    }
    let value: Value = serde_json::from_str(said).map_err(|_| Error::NotAnObject)?;
    let object = value.as_object().ok_or(Error::NotAnObject)?;
    let text = |key: &str| object.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
    let status = match object.get("status").and_then(Value::as_str) {
        Some("searching") => Status::Searching,
        Some("failed") => Status::Failed,
        Some("none") => Status::None,
        Some("found") => Status::Found,
        _ => Status::Idle,
    };
    let mut page = Page {
        status,
        source: text("source"),
        notice: text("notice"),
        revision: text("revision"),
        can_change_source: object.get("can_change_source").and_then(Value::as_bool).unwrap_or(false),
        ..Page::default()
    };
    if status == Status::Found {
        let document = object.get("document");
        let layer = object
            .get("translation")
            .and_then(Value::as_u64)
            .and_then(|at| document?.get("layers")?.as_array()?.get(usize::try_from(at).ok()?));
        let translated = |index: usize| {
            layer?
                .get("lines")?
                .as_array()?
                .iter()
                .find(|l| l.get("line").and_then(Value::as_u64) == u64::try_from(index).ok())?
                .get("text")?
                .as_str()
                .map(str::to_string)
        };
        if let Some(lines) = document.and_then(|d| d.get("lines")).and_then(Value::as_array) {
            for (index, line) in lines.iter().enumerate() {
                page.lines.push(Line {
                    start_ms: line.get("start_ms").and_then(Value::as_u64),
                    text: line.get("text").and_then(Value::as_str).unwrap_or_default().to_string(),
                    translation: translated(index).filter(|t| !t.trim().is_empty()),
                });
            }
        }
        page.synced = page.lines.iter().any(|l| l.start_ms.is_some());
    }
    Ok(page)
}

/// The rows and the index of the row to keep in view.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Rows {
    pub rows: Vec<Row>,
    pub focus: usize,
}

fn clock(ms: u64) -> String {
    let s = ms / 1000;
    format!("{:02}:{:02}", s / 60, s % 60)
}

/// The page as rows. `current` is the index of the sung line, negative while none is.
pub fn rows(page: &Page, current: i32) -> Rows {
    let t = chilpa_i18n::t;
    let mut out = Rows::default();
    let note = |out: &mut Rows, key: &str, said: &str| {
        if !said.trim().is_empty() {
            out.rows.push((t(key), said.trim().to_string()));
        }
    };
    match page.status {
        Status::Idle => out.rows.push((t("Lyrics"), t("Nothing is playing"))),
        Status::Searching => out.rows.push((t("Lyrics"), t("Searching"))),
        Status::Failed => out.rows.push((t("Lyrics"), t("The search failed"))),
        Status::None => out.rows.push((t("Lyrics"), t("No lyrics"))),
        Status::Found => {
            note(&mut out, "Source", &page.source);
            let kind = if page.synced { "Follows the music" } else { "Does not follow the music" };
            out.rows.push((t("Timing"), t(kind)));
        }
    }
    note(&mut out, "Notice", &page.notice);
    if page.status != Status::Found {
        return out;
    }
    let head = out.rows.len();
    for (index, line) in page.lines.iter().enumerate() {
        let sung = i32::try_from(index).is_ok_and(|i| i == current);
        let when = line.start_ms.map_or_else(|| (index + 1).to_string(), clock);
        let key = if sung { format!("> {when}") } else { when };
        if sung {
            out.focus = out.rows.len();
        }
        out.rows.push((key, line.text.clone()));
        if let Some(said) = &line.translation {
            out.rows.push(("->".to_string(), said.clone()));
        }
    }
    if out.focus == 0 {
        out.focus = head.min(out.rows.len().saturating_sub(1));
    }
    out
}

#[cfg(test)]
mod tests;
