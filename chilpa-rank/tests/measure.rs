//! The measure of #266: 40 well-known songs typed the way people type them, against a library of a few of
//! them and the answers of a source shaped like a real service's (the cover bands' records of the same
//! name, karaoke, tributes, namesakes, the original with or without the source's own "top").
//! The right recording has to be among the first three rows of the page; the old page (the library, then
//! the source's records, songs and playlists as they came) is counted the same way, for the figures.

use chilpa_rank::{arrange, Candidate, Kind};

const SONGS: [(&str, &str); 40] = [
    ("Mississippi Queen", "Mountain"), ("Yesterday", "The Beatles"), ("Hotel California", "Eagles"), ("Bohemian Rhapsody", "Queen"),
    ("Stairway to Heaven", "Led Zeppelin"), ("Smells Like Teen Spirit", "Nirvana"), ("Imagine", "John Lennon"), ("Hey Jude", "The Beatles"),
    ("Purple Haze", "Jimi Hendrix"), ("Sweet Child o' Mine", "Guns N' Roses"), ("Comfortably Numb", "Pink Floyd"), ("Back in Black", "AC/DC"),
    ("Paranoid", "Black Sabbath"), ("Space Oddity", "David Bowie"), ("Wish You Were Here", "Pink Floyd"), ("Layla", "Derek and the Dominos"),
    ("Born to Run", "Bruce Springsteen"), ("Roxanne", "The Police"), ("Africa", "Toto"), ("Take on Me", "a-ha"),
    ("Superstition", "Stevie Wonder"), ("Let It Be", "The Beatles"), ("Heroes", "David Bowie"), ("Black Dog", "Led Zeppelin"),
    ("Riders on the Storm", "The Doors"), ("Fortunate Son", "Creedence Clearwater Revival"), ("Blue Monday", "New Order"), ("Heart of Glass", "Blondie"),
    ("Albatross", "Fleetwood Mac"), ("Hurt", "Johnny Cash"), ("Nantucket Sleighride", "Mountain"), ("Don't Stop Believin'", "Journey"),
    ("Karma Police", "Radiohead"), ("Wonderwall", "Oasis"), ("Losing My Religion", "R.E.M."), ("Under Pressure", "Queen"),
    ("Brown Sugar", "The Rolling Stones"), ("Whole Lotta Love", "Led Zeppelin"), ("Blackbird", "The Beatles"), ("Time", "Pink Floyd"),
];

fn row(kind: Kind, title: &str, by: &str, top: bool, library: bool) -> Candidate {
    Candidate { kind, title: title.into(), by: by.into(), album: String::new(), top, library }
}

/// How people type it: 14 the title, 17 artist and title in either order, 9 with one slip (two letters of
/// the longest word swapped).
fn typed(at: usize) -> String {
    let (title, artist) = SONGS[at];
    let slip = |text: &str| {
        let mut words: Vec<Vec<char>> = text.split(' ').map(|w| w.chars().collect()).collect();
        let longest = (0..words.len()).max_by_key(|&i| words[i].len()).unwrap();
        let w = &mut words[longest];
        let n = w.len();
        w.swap(n / 2, n / 2 + 1);
        words.iter().map(|w| w.iter().collect::<String>()).collect::<Vec<_>>().join(" ")
    };
    match at {
        0..=13 => title.to_lowercase(),
        14..=30 => if at.is_multiple_of(2) { format!("{artist} {title}") } else { format!("{title} {artist}") }.to_lowercase(),
        31..=34 => slip(&title.to_lowercase()),
        _ => format!("{} {}", artist.to_lowercase(), slip(&title.to_lowercase())),
    }
}

/// What the library holds: one song in three, with the record and the artist, and one namesake.
fn library(at: usize) -> Vec<Candidate> {
    let (title, artist) = SONGS[at];
    if !at.is_multiple_of(3) { return Vec::new(); }
    vec![row(Kind::Artist, artist, "", false, true), row(Kind::Album, &format!("{artist} Live"), artist, false, true),
        row(Kind::Song, title, artist, false, true)]
}

/// What a source answers: records by cover bands first, as it did for the song that began this, the songs
/// with the original in the first or second place (after an unmarked cover for one in four), and for two
/// songs in three the source's own "top".
fn answer(at: usize) -> Vec<Candidate> {
    let (title, artist) = SONGS[at];
    let mut out = vec![row(Kind::Artist, &format!("{artist} Tribute Band"), "", false, false), row(Kind::Artist, artist, "", false, false)];
    for band in ["Karaoke Stars", "The Cover Kings", "Studio Players", "Lullaby Renditions", "Tribute Heroes", "Rock Revival", "Hit Factory"] {
        out.push(row(Kind::Album, title, band, false, false));
        out.push(row(Kind::Album, &format!("{title}: The Tribute"), band, false, false));
    }
    let original = row(Kind::Song, title, artist, !at.is_multiple_of(3), false);
    let mut songs = vec![row(Kind::Song, &format!("{title} (Karaoke Version)"), "Karaoke Stars", false, false), row(Kind::Song, title, "Studio Players", false, false),
        row(Kind::Song, &format!("{title} (Live)"), artist, false, false), row(Kind::Song, &format!("Not {title}"), "Somebody", false, false)];
    songs.insert(if at % 4 == 3 { 1 } else { at % 2 }, original);
    out.extend(songs);
    out.push(row(Kind::Album, &format!("Best of {artist}"), artist, false, false));
    out.push(row(Kind::Playlist, &format!("This is {artist}"), "", false, false));
    out
}

fn right(c: &Candidate, at: usize) -> bool {
    c.kind == Kind::Song && c.title == SONGS[at].0 && c.by == SONGS[at].1
}

/// The old page: the library's artists, records and songs, then the source's records, songs and playlists
/// (its artists were not shown).
fn before(at: usize) -> Vec<Candidate> {
    let (lib, src) = (library(at), answer(at));
    let pick = |from: &[Candidate], kind| from.iter().filter(|c| c.kind == kind).cloned().collect::<Vec<_>>();
    [Kind::Artist, Kind::Album, Kind::Song].into_iter().flat_map(|k| pick(&lib, k))
        .chain([Kind::Album, Kind::Song, Kind::Playlist].into_iter().flat_map(|k| pick(&src, k))).collect()
}

fn after(at: usize) -> Vec<Candidate> {
    let all: Vec<Candidate> = library(at).into_iter().chain(answer(at)).collect();
    let order = arrange(&typed(at), &all);
    order.best.into_iter().chain(order.groups.iter().flat_map(|g| g.iter().take(5).copied())).map(|i| all[i].clone()).collect()
}

#[test]
fn the_right_recording_is_among_the_first_three_rows_for_at_least_36_of_40() {
    let first3 = |rows: Vec<Candidate>, at| rows.iter().take(3).any(|c| right(c, at));
    let (old, new): (Vec<usize>, Vec<usize>) = ((0..40).filter(|&at| first3(before(at), at)).collect(), (0..40).filter(|&at| first3(after(at), at)).collect());
    let missed: Vec<String> = (0..40).filter(|at| !new.contains(at)).map(|at| format!("{} ({})", typed(at), SONGS[at].0)).collect();
    eprintln!("first three rows: before {} of 40, after {} of 40; missed after: {missed:?}", old.len(), new.len());
    assert!(new.len() >= 36, "after: {} of 40; missed {missed:?}", new.len());
    assert!(old.len() < new.len(), "the old page was not worse: {} of 40", old.len());
}
