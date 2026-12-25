//! The control protocol of a player process (issue 38): messages, frames, limits and the
//! version rule, and the state model and mirror (`state`, `mirror`: the player's state and the
//! copy a window keeps, snapshot plus changes). Pure data and bytes: no terminal, no Chilpa; the Unix
//! socket transport is the module `unix` and the per-client writer threads are `writer`, so that
//! Chilpa could take the crate as it is.
//! The model types are not the wire types: they are not re-exported at the root, see the README.
//! `script` is the shared scaffolding of the tests and the fuzz targets (bytes into operations),
//! public so that `fuzz/` can use it; it is not part of the protocol.
//!
//! # Provisional envelope
//!
//! The envelope (`Hello`, `Welcome`, `Refused`, `Shutdown`), the version rule and the framing are
//! **provisional** until the player process (PR 4 of the design) ships in a release or a COPR
//! build: only then can a player and a window be of different versions. A second opinion on the
//! envelope is pending and may change it before that. Nothing in the docs or the tests says it
//! can never change; the golden files under `tests/fixtures/v1` are the current shape, and a
//! change to the envelope changes them in the same pull request.
//!
//! # Wire
//!
//! A frame is a 4-byte little-endian length and then one UTF-8 JSON message (`frame`). Every
//! message is a JSON object with a `type` field. A reader ignores fields it does not know, answers
//! a command it does not know with `unsupported` and skips a change it does not know (the
//! `Unknown` variants), so a 1.x peer can add fields, commands and changes without a new major.
//!
//! # Limits
//!
//! Checked on both ends: a frame of 1 MiB, a string of 4 KiB (a cover piece, 256 KiB as base64
//! text, is the one exception), a list of 5 000 entries and nesting 8 deep. Past a limit the
//! result is an [`Error`], and the caller closes that connection.
//!
//! # Numbers
//!
//! Ids and counters are `u64`. A reader in a language whose numbers are doubles (JavaScript) loses
//! the low bits above 2^53; a client written in one reads them as text. Positions are whole
//! milliseconds and the rate whole thousandths, so no message holds a floating point number.

pub mod error;
pub mod frame;
pub mod message;
pub mod convert;
pub mod mirror;
pub mod observe;
pub mod script;
pub mod state;
#[cfg(unix)]
pub mod unix;
pub mod version;
#[cfg(unix)]
pub mod writer;

pub use error::{Error, Result};
pub use frame::{
    decode_message, encode_frame, encode_message, read_frame, write_frame, FrameDecoder, MAX_COVER_B64, MAX_DEPTH,
    MAX_FRAME, MAX_LIST, MAX_STRING,
};
pub use message::*;
pub use version::{Mismatch, Version, CURRENT};
