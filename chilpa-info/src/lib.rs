//! The page about a track and its album: Chilpa's two answers (the track's and the record's) and
//! what the transport says of the signal path, as rows `(key, text)` for a sheet.
//!
//! Why: the answers are JSON from the facade, filled in on a background thread, so this crate only
//! reads them; it never fetches, never touches the terminal and never trusts their shape. A
//! missing or odd part is left out. Text is wrapped here and cut by the caller (`ui::fit`), since
//! only the caller knows the controls and the width of the screen.
//!
//! Invariants: a heading row has an empty key and no `:` and no double space in its text (the
//! sheet draws those bold); every other row has a key that is not empty.

use serde_json::Value;

/// A row of the page: `(key, text)`.
pub type Row = (String, String);

/// What the transport says of the track that plays; empty for a track that does not.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    pub source: String,
    pub output: String,
    pub status: String,
    pub summary: String,
    pub processing: String,
}

/// An answer that is not JSON of the expected kind.
#[derive(Debug, PartialEq)]
pub enum Error {
    NotAnObject,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotAnObject => f.write_str(&chilpa_i18n::t("The answer about the track could not be read")),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

/// One answer of the facade, read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub facts: Vec<Row>,
    pub quality: Vec<Row>,
    pub credits: Vec<Row>,
    pub origin: String,
    pub link: String,
    pub description: String,
    pub file: Option<Row>,
    pub loading: bool,
    pub failed: bool,
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().trim().to_string()
}

fn pairs(v: &Value) -> Vec<Row> {
    v.as_array().into_iter().flatten()
        .map(|f| (text(&f["label"]), text(&f["value"])))
        .filter(|(k, v)| !k.is_empty() && !v.is_empty()).collect()
}

fn roles(v: &Value) -> String {
    match v {
        Value::String(s) => s.trim().to_string(),
        Value::Array(a) => a.iter().map(|r| if r.is_string() { text(r) } else { text(&r["name"]) }).filter(|r| !r.is_empty()).collect::<Vec<_>>().join(", "),
        _ => String::new(),
    }
}

/// Reads an answer of `now_track_about`, `track_about` or `album_about`. An empty answer (`{}`,
/// nothing chosen) is an empty part.
pub fn parse(answer: &str) -> Result<Part> {
    let v: Value = serde_json::from_str(answer).map_err(|_| Error::NotAnObject)?;
    if !v.is_object() {
        return Err(Error::NotAnObject);
    }
    let credits = v["credits"].as_array().into_iter().flatten()
        .map(|c| (text(&c["name"]), roles(&c["roles"]))).filter(|(n, _)| !n.is_empty()).collect();
    let file = v["file"].as_object().map(|_| {
        let note = text(&v["file"]["note"]);
        let value = text(&v["file"]["value"]);
        (text(&v["file"]["title"]), if note.is_empty() { value } else { format!("{value} ({note})") })
    }).filter(|(k, v)| !k.is_empty() && !v.is_empty());
    Ok(Part {
        title: text(&v["heading"]["title"]),
        artist: text(&v["heading"]["artist"]),
        album: text(&v["heading"]["album"]),
        facts: pairs(&v["facts"]),
        quality: pairs(&v["technical"]),
        credits,
        origin: text(&v["origin"]),
        link: text(&v["link"]),
        description: text(&v["description"]),
        file,
        loading: v["loading"] == true,
        failed: v["failed"] == true,
    })
}

/// `text` cut into lines of at most `width` columns at spaces; a word longer than a line stays whole
/// (the caller cuts it). Columns are counted as characters, which is exact for the scripts that
/// use spaces and generous for the rest.
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(8);
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let (used, add) = (line.chars().count(), word.chars().count());
            if !line.is_empty() && used + 1 + add > width {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        if !line.is_empty() {
            lines.push(line);
        }
    }
    lines
}

fn heading(rows: &mut Vec<Row>, what: &str) {
    rows.push((String::new(), chilpa_i18n::t(what)));
}

fn section(rows: &mut Vec<Row>, what: &str, body: Vec<Row>) {
    if !body.is_empty() {
        heading(rows, what);
        rows.extend(body);
    }
}

/// The rows of the page: the track, its album, the signal path. `width` is the room for a text.
pub fn rows(track: &Part, album: &Part, path: &Path, width: usize) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut about: Vec<Row> = Vec::new();
    for (what, said) in [("Title", &track.title), ("Artist", &track.artist), ("Album", &album.album)] {
        let said = if what == "Album" && said.is_empty() { &track.album } else { said };
        if !said.is_empty() {
            about.push((chilpa_i18n::t(what), said.clone()));
        }
    }
    about.extend(track.facts.iter().cloned());
    about.extend(track.file.iter().cloned());
    section(&mut rows, "Track", about);
    section(&mut rows, "Credits", track.credits.clone());
    section(&mut rows, "Quality", track.quality.clone());
    let mut sig = Vec::new();
    for (what, said) in [("Source", &path.source), ("Output", &path.output), ("Verdict", &path.status), ("Summary", &path.summary), ("Processing", &path.processing)] {
        if !said.is_empty() {
            sig.push((chilpa_i18n::t(what), said.clone()));
        }
    }
    section(&mut rows, "Signal path", sig);
    let mut record = album.facts.clone();
    if !album.quality.is_empty() {
        record.extend(album.quality.iter().cloned());
    }
    section(&mut rows, "Album", record);
    section(&mut rows, "Album credits", album.credits.clone());
    if !album.description.is_empty() {
        heading(&mut rows, "About the album");
        rows.extend(wrap(&album.description, width).into_iter().map(|l| (" ".to_string(), l)));
    }
    let mut origin: Vec<Row> = Vec::new();
    for part in [track, album] {
        if !part.origin.is_empty() && !origin.iter().any(|(_, o)| *o == part.origin) {
            origin.push((chilpa_i18n::t("Source of the text"), part.origin.clone()));
        }
        if !part.link.is_empty() {
            origin.push((chilpa_i18n::t("Link"), part.link.clone()));
        }
    }
    section(&mut rows, "Where it comes from", origin);
    if track.loading || album.loading {
        rows.push((" ".into(), chilpa_i18n::t("Fetching more about it…")));
    } else if track.failed || album.failed {
        rows.push((" ".into(), chilpa_i18n::t("More about it could not be fetched; this is what is on disk")));
    }
    if rows.is_empty() {
        rows.push((" ".into(), chilpa_i18n::t("Nothing is known about it")));
    }
    rows
}

#[cfg(test)]
mod tests;
