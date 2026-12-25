//! The reasons, as data and as plain English.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// The song the list starts from.
    Seed,
    SameArtist,
    SimilarArtist,
    /// Both artists are on this album (a compilation, a soundtrack).
    SharedAlbum(String),
    SameComposer(String),
    /// A genre of the song that the seed, or other songs of its artist, have too.
    SameGenre(String),
    /// A genre of the song that artists with the seed's genres also play.
    NearGenre(String),
    /// The song has no genre that fits; other songs of its artist have this one.
    ArtistGenre(String),
    /// Played in the same sessions as the seed, this many times.
    PlayedTogether(u32),
    SameYear(u16),
    /// The song's year, and how far it is from the seed's, or from the middle
    /// year of the seed's artist when the seed has none.
    NearYear {
        year: u16,
        apart: u16,
    },
    /// The song has no year; its artist's songs are from around then.
    ArtistYear(u16),
    SameLabel(String),
    Liked,
    Rated(u8),
    /// Nothing closer is left (only in a list that goes on, [`crate::Endless`]).
    FurtherAway,
}

impl Why {
    /// A few words, in English, lower case. Tag text (a genre) is as tagged.
    pub fn plain(&self) -> String {
        match self {
            Why::Seed => "the song you started from".into(),
            Why::SameArtist => "same artist".into(),
            Why::SimilarArtist => "similar artist".into(),
            Why::SharedAlbum(a) => format!("artists share an album ({a})"),
            Why::SameComposer(c) => format!("same composer ({c})"),
            Why::SameGenre(g) => format!("same genre ({g})"),
            Why::NearGenre(g) => format!("related genre ({g})"),
            Why::ArtistGenre(g) => format!("artist plays {g}"),
            Why::PlayedTogether(1) => "played together once".into(),
            Why::PlayedTogether(n) => format!("played together {n} times"),
            Why::SameYear(y) => format!("same year ({y})"),
            Why::NearYear { year, .. } => format!("from {year}"),
            Why::ArtistYear(y) => format!("from around {y}"),
            Why::SameLabel(l) => format!("same label ({l})"),
            Why::Liked => "you liked it".into(),
            Why::Rated(r) => format!("you rated it {r} of 5"),
            Why::FurtherAway => "further away, nothing closer is left".into(),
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
