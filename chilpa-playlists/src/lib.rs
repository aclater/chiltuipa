//! What a playlist screen does apart from drawing it.
//!
//! The terminal part reads the playlists through `chilpa-api` and draws; the
//! decisions are here, as plain data: what a playlist may be called
//! ([`name`]), what the playlist words of the command line mean
//! ([`command`]), the picker that chooses where tracks go ([`picker`]) and the
//! one question before a delete ([`confirm`]).
//!
//! No terminal code, no I/O, no Chilpa crate. Nothing here reads or writes a
//! playlist, a library or a file: the caller does, with the facade's own calls,
//! so the storage and its format stay Chilpa's. Errors are enums whose
//! `Display` is the English msgid; the caller translates it with `t()`.

pub mod command;
pub mod confirm;
pub mod name;
pub mod origin;
pub mod picker;

pub use command::{parse, Command, CommandError};
pub use confirm::Confirm;
pub use name::{clean, NameError, MAX_NAME};
pub use origin::{marked, plain, Why, MAX_ORIGIN, delete_refusal, DeleteRefusal, deleted_msgid};
pub use picker::{Choice, PickError, Picker, Row, Target};

/// The crate's result type.
pub type Result<T> = std::result::Result<T, CommandError>;
