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

/// The build and the protocol version this program says it is. With `CHILPA_DEV=1` the environment
/// can make a different pair (`CHILTUIPA_TEST_BUILD`, `CHILTUIPA_TEST_PROTOCOL` as `MAJOR.MINOR`), so that the
/// version rules can be tried with two real processes; without it the variables are not looked at.
pub fn identity() -> (String, chilpa_remote::Version) {
    identity_from(|name| std::env::var(name).ok())
}

/// [`identity`] with the environment given, so that it can be tried without changing this process's own.
pub fn identity_from(var: impl Fn(&str) -> Option<String>) -> (String, chilpa_remote::Version) {
    let mut build = env!("CHILTUIPA_VERSION").to_string();
    let mut protocol = chilpa_remote::CURRENT;
    if var("CHILPA_DEV").as_deref() == Some("1") {
        if let Some(other) = var("CHILTUIPA_TEST_BUILD") {
            build = other;
        }
        if let Some((major, minor)) = var("CHILTUIPA_TEST_PROTOCOL").as_deref().and_then(|v| v.split_once('.')) {
            if let (Ok(major), Ok(minor)) = (major.parse(), minor.parse()) {
                protocol = chilpa_remote::Version { major, minor };
            }
        }
    }
    (build, protocol)
}

#[cfg(test)]
mod tests {
    use super::identity_from;

    fn with(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |name| pairs.iter().find(|(k, _)| *k == name).map(|(_, v)| v.to_string())
    }

    #[test]
    fn the_test_pair_works_only_with_chilpa_dev_1() {
        let own = identity_from(with(&[]));
        assert_eq!(own.0, env!("CHILTUIPA_VERSION"));
        assert_eq!(own.1, chilpa_remote::CURRENT);
        let set = &[("CHILTUIPA_TEST_BUILD", "9.9.9"), ("CHILTUIPA_TEST_PROTOCOL", "7.3")];
        assert_eq!(identity_from(with(set)), own, "without CHILPA_DEV nothing changes");
        for off in ["0", "", "yes", "true"] {
            let pairs: &'static [(&str, &str)] = Box::leak(vec![("CHILPA_DEV", off), set[0], set[1]].into_boxed_slice());
            assert_eq!(identity_from(with(pairs)), own, "CHILPA_DEV={off}");
        }
        let on: &'static [(&str, &str)] = Box::leak(vec![("CHILPA_DEV", "1"), set[0], set[1]].into_boxed_slice());
        let got = identity_from(with(on));
        assert_eq!(got.0, "9.9.9");
        assert_eq!((got.1.major, got.1.minor), (7, 3));
    }

    #[test]
    fn a_badly_written_protocol_is_ignored() {
        let pairs: &'static [(&str, &str)] = &[("CHILPA_DEV", "1"), ("CHILTUIPA_TEST_PROTOCOL", "two")];
        assert_eq!(identity_from(with(pairs)).1, chilpa_remote::CURRENT);
    }
}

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
