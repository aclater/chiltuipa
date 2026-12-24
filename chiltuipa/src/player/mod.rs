//! The player process's parts ([#38](https://github.com/aclater/chiltuipa/issues/38)): the engine
//! the host of `chilpa-tui-player` asks to play, on Chilpa's facade. The process itself and the
//! window as its client come in later pull requests.

pub mod engine;
pub mod process;

pub use engine::FacadeEngine;
