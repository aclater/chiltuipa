//! The data of the home page.
//!
//! Which sections Home has, in which order, how many rows each shows and how
//! it is drawn (the choice Chilpa keeps under `ui.home.sections`, read and
//! written in its form); what to ask `chilpa-api` for each; the rows as plain
//! cards; and the terminal frontend's own choices of view and first page.
//!
//! No terminal code, no I/O, no Chilpa crate. The caller (the terminal part)
//! reads the preference with `Chilpa::preference`, asks `chilpa-api` for each
//! [`Request`], copies the answer into [`Rows`], calls [`compose`], draws the
//! [`Shelf`]s and, after a change, keeps the text [`encode`] gives with
//! `Chilpa::remember_preference`. Titles are English msgids Chilpa's catalogs
//! hold; pass them through `chilpa_i18n::t`.
//!
//! What it does not cover: see the README.

mod choice;
mod rows;
mod view;

pub use choice::{choices, encode, move_section, order, parse, Choice, Kind, Request, Section, Spec, AVAILABLE, PREFERENCE};
pub use rows::{compose, playlists, AlbumCard, PlaylistCard, Rows, Shelf, TrackCard};
pub use view::{Start, View, Views};
