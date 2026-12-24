//! The player process's parts ([#38](https://github.com/aclater/chiltuipa/issues/38)): the engine
//! the host of `chilpa-tui-player` asks to play, on Chilpa's facade. The process itself and the
//! window as its client ([`client`]) come in later pull requests.

pub mod client;
pub mod engine;
pub mod process;
pub mod start;

pub use client::RemotePlayer;
pub use engine::FacadeEngine;
