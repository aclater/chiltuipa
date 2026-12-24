//! Sonos speakers over the UPnP interface they publish. A speaker is a UPnP renderer, so it is found, described and played to as
//! `chilpa-cast` does for any renderer; this crate adds what is Sonos only: the rooms and groups, the volume of a room and of a group,
//! what a speaker can play, and the queue. Nothing here draws or reads a terminal. Everything that comes from the network is untrusted:
//! every call has a deadline, every read a size limit, and bad input is an `Error`, never a panic.
pub mod description;
pub mod http;
pub mod soap;
pub mod ssdp;
pub mod text;
pub mod topology;
pub mod volume;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// No answer within the deadline, or the connection failed.
    Network,
    /// An answer larger than the limit for it.
    TooLarge,
    /// A description or reply that is not what a speaker sends.
    Description,
    /// The speaker answered with something that is not valid HTTP or SOAP.
    Protocol,
    /// The speaker refused: a UPnP error code, or the HTTP status when it gave none.
    Fault(u16),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let text = match self {
            Self::Network => chilpa_i18n::t("The renderer did not answer. Check its connection."),
            Self::TooLarge | Self::Description => chilpa_i18n::t("The renderer description could not be read."),
            Self::Protocol | Self::Fault(_) => chilpa_i18n::t("The renderer refused the command."),
        };
        f.write_str(&text)
    }
}
impl std::error::Error for Error {}
