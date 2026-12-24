//! The control protocol of the player process, as plain data and rules (no terminal, no Chilpa,
//! no dependency).
//!
//! This part holds the **state model** ([`State`]: the player's side, applies one [`Op`] and says
//! what changed) and the **mirror** ([`Mirror`]: a window's side, built from one snapshot and the
//! changes after it). Messages on the wire, frames and the socket are other modules of this crate.

pub mod mirror;
pub mod script;
pub mod state;

pub use mirror::{ChangeFault, Mirror, MirrorError, SnapshotBegin, SnapshotFault, Update};
pub use state::{
    At, Change, CmdResult, ErrCode, Event, ItemId, Mode, Model, NowPlaying, Op, Outcome, QueueItem,
    Snapshot, State, Transport, MAX_CHUNK, MAX_ENQUEUE, MAX_QUEUE, MAX_TEXT,
};
