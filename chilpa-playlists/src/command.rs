//! The playlist words of the command line.
//!
//! ```text
//! playlists                  open the list of playlists
//! playlist new NAME          make an empty playlist (also: create)
//! playlist add [TEXT]        choose a playlist for the selected track or record
//! playlist play              play the open or selected playlist
//! playlist delete            delete the open or selected playlist, after a question
//! playlist queue             add the open or selected smart playlist to the queue
//! playlist freeze            keep the open or selected smart playlist as a playlist (also: save)
//! ```
//!
//! Invariants: `parse` never panics on any text; a line whose first word is
//! not `playlist` or `playlists` is `Ok(None)` so that the caller can go on to
//! the next owner of the line; every name that comes out went through
//! [`clean`].

use crate::name::{clean, NameError};
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    List,
    New(String),
    /// The text the picker starts with.
    Add(String),
    Play,
    /// A smart playlist put at the end of the queue.
    Queue,
    /// A smart playlist kept as a playlist of its own, as it is now.
    Freeze,
    Delete,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandError {
    Name(NameError),
    /// The word after `playlist` is not one of ours.
    Unknown,
    /// A word that takes nothing was given something.
    NoArgument,
}

impl fmt::Display for CommandError {
    /// The English msgids; the caller translates.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CommandError::Name(why) => why.fmt(f),
            CommandError::Unknown => f.write_str("playlist: new NAME, add, play, queue, freeze, delete, or playlists to list them"),
            CommandError::NoArgument => f.write_str("That playlist word takes no argument"),
        }
    }
}

impl std::error::Error for CommandError {}

impl From<NameError> for CommandError {
    fn from(why: NameError) -> Self {
        CommandError::Name(why)
    }
}

/// What the typed line (without its colon) asks of the playlists. `Ok(None)`
/// when the line is not about playlists.
pub fn parse(typed: &str) -> Result<Option<Command>, CommandError> {
    let typed = typed.trim();
    let (word, rest) = typed.split_once(char::is_whitespace).map_or((typed, ""), |(word, rest)| (word, rest.trim()));
    let bare = |command: Command| if rest.is_empty() { Ok(Some(command)) } else { Err(CommandError::NoArgument) };
    match word {
        "playlists" => bare(Command::List),
        "playlist" => {
            let (verb, argument) = rest.split_once(char::is_whitespace).map_or((rest, ""), |(verb, argument)| (verb, argument.trim()));
            match verb {
                "" | "list" if argument.is_empty() => Ok(Some(Command::List)),
                "new" | "create" => Ok(Some(Command::New(clean(argument)?))),
                "add" => Ok(Some(Command::Add(argument.chars().filter(|c| !c.is_control()).collect()))),
                "play" if argument.is_empty() => Ok(Some(Command::Play)),
                "delete" | "remove" if argument.is_empty() => Ok(Some(Command::Delete)),
                "queue" if argument.is_empty() => Ok(Some(Command::Queue)),
                "freeze" | "save" if argument.is_empty() => Ok(Some(Command::Freeze)),
                "play" | "delete" | "remove" | "list" | "queue" | "freeze" | "save" => Err(CommandError::NoArgument),
                _ => Err(CommandError::Unknown),
            }
        }
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words() {
        assert_eq!(parse("playlists"), Ok(Some(Command::List)));
        assert_eq!(parse("playlist"), Ok(Some(Command::List)));
        assert_eq!(parse("playlist new  Late night "), Ok(Some(Command::New("Late night".into()))));
        assert_eq!(parse("playlist add jazz"), Ok(Some(Command::Add("jazz".into()))));
        assert_eq!(parse("playlist add"), Ok(Some(Command::Add(String::new()))));
        assert_eq!(parse("playlist play"), Ok(Some(Command::Play)));
        assert_eq!(parse("playlist delete"), Ok(Some(Command::Delete)));
        assert_eq!(parse("playlist queue"), Ok(Some(Command::Queue)));
        assert_eq!(parse("playlist freeze"), Ok(Some(Command::Freeze)));
        assert_eq!(parse("playlist save"), Ok(Some(Command::Freeze)));
        assert_eq!(parse("playlist queue now"), Err(CommandError::NoArgument));
        assert_eq!(parse("seek 20"), Ok(None));
        assert_eq!(parse("playlist new"), Err(CommandError::Name(NameError::Empty)));
        assert_eq!(parse("playlist delete all"), Err(CommandError::NoArgument));
        assert_eq!(parse("playlist burn"), Err(CommandError::Unknown));
        assert_eq!(parse("playlists now"), Err(CommandError::NoArgument));
    }
}
