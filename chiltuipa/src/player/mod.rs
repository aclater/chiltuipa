//! The player process's parts ([#38](https://github.com/chiltuipa/chiltuipa/issues/38)): the engine
//! the host of `chilpa-tui-player` asks to play, on Chilpa's facade. The process itself, the window
//! as its client ([`client`]) and what lets a window go while its music plays on (`front`).

pub mod client;
pub mod engine;
#[cfg(target_os = "linux")]
pub mod front;
pub mod process;
pub mod start;

pub use client::RemotePlayer;
pub use engine::FacadeEngine;

/// Where a window cannot leave its music behind by itself, there is no process in front of it.
#[cfg(not(target_os = "linux"))]
pub mod front {
    pub struct Front(std::convert::Infallible);

    pub fn split() -> Option<Front> {
        None
    }

    impl Front {
        pub fn gone(&self) -> bool {
            match self.0 {}
        }

        pub fn release(self, _: &str) {
            match self.0 {}
        }
    }
}
