//! The reasons, as data and as plain English.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// The song the list starts from.
    Seed,
    SameArtist,
    SimilarArtist,
    /// A genre both have (the song's own spelling).
    SameGenre(String),
    /// Played in the same sessions as the seed, this many times.
    PlayedTogether(u32),
    SameYear(u16),
    /// From a nearby year: the year, and how close (within this many years).
    NearYear { year: u16, within: u16 },
    SameAlbum,
    Liked,
    Rated(u8),
}

impl Why {
    /// A few words, in English, lower case. Tag text (a genre) is as tagged.
    pub fn plain(&self) -> String {
        match self {
            Why::Seed => "the song you started from".into(),
            Why::SameArtist => "same artist".into(),
            Why::SimilarArtist => "similar artist".into(),
            Why::SameGenre(g) => format!("same genre ({g})"),
            Why::PlayedTogether(1) => "played together once".into(),
            Why::PlayedTogether(n) => format!("played together {n} times"),
            Why::SameYear(y) => format!("same year ({y})"),
            Why::NearYear { year, within } => format!("from {year}, within {within} years"),
            Why::SameAlbum => "same album".into(),
            Why::Liked => "you liked it".into(),
            Why::Rated(r) => format!("you rated it {r} of 5"),
        }
    }
}

/// The reasons as one sentence fragment, first letter capital. Never empty
/// for a non-empty list.
pub fn sentence(why: &[Why]) -> String {
    let s = why.iter().map(Why::plain).collect::<Vec<_>>().join(", ");
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}
