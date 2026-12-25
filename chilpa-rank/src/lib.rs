//! The order of a search page: the best result, then a few of each kind.
//!
//! Invariants: the order depends only on the words typed and on what each result says of itself, never on
//! the clock or on chance; results of the same worth keep the order they came in (the library's first); a
//! result is in exactly one place, the best one in no group; nothing is dropped.

/// What a result is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Artist,
    Song,
    Album,
    Playlist,
}

/// What a result says of itself.
#[derive(Clone, Debug)]
pub struct Candidate {
    pub kind: Kind,
    /// The name of an artist, the title of the rest.
    pub title: String,
    /// The artist of a song or a record.
    pub by: String,
    pub album: String,
    /// The source calls it its best result.
    pub top: bool,
    /// It is in the listener's own library.
    pub library: bool,
}

/// The place of each result, as positions in the list that was given: the best one, and the groups in the
/// order artists, songs, albums, playlists.
#[derive(Debug, PartialEq, Eq)]
pub struct Order {
    pub best: Option<usize>,
    pub groups: [Vec<usize>; 4],
}

/// A score from this puts a result first of all.
const BEST: i32 = 70;
/// Words that say a recording is not the original, unless they were typed.
const COVERS: [&str; 6] = ["karaoke", "tribute", "cover", "covers", "lullaby", "quartet"];
const COVER_PHRASES: [&str; 5] = ["made famous", "originally performed", "in the style of", "backing track", "rendition of"];

/// Words of a text: lower case, letters and digits only.
pub fn words(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_owned).collect()
}

/// The title without what is added to it: "(Live)", "[Remastered 2009]", " - Remastered".
fn core(title: &str) -> &str {
    let end = [title.find('('), title.find('['), title.find(" - "), title.find(" – ")].into_iter().flatten().min().unwrap_or(title.len());
    title[..end].trim()
}

/// Equal, or one letter wrong, added, left out or swapped (words of four letters or more).
fn near(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len() < 4 || b.len() < 4 || a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    if a.len() == b.len() {
        let wrong: Vec<usize> = (0..a.len()).filter(|&i| a[i] != b[i]).collect();
        return wrong.len() == 1 || (wrong.len() == 2 && wrong[1] == wrong[0] + 1 && a[wrong[0]] == b[wrong[1]] && a[wrong[1]] == b[wrong[0]]);
    }
    let (long, short) = if a.len() > b.len() { (&a, &b) } else { (&b, &a) };
    let at = (0..short.len()).find(|&i| long[i] != short[i]).unwrap_or(short.len());
    long[at + 1..] == short[at..]
}

/// 2 when the word is among those, 1 when one is near it, else 0.
fn level(word: &str, pool: &[String]) -> u8 {
    if pool.iter().any(|p| p == word) { 2 } else if pool.iter().any(|p| near(word, p)) { 1 } else { 0 }
}

/// The least level of the words, when all of them are in the pool.
fn all(words: &[String], pool: &[String]) -> u8 {
    words.iter().map(|w| level(w, pool)).min().unwrap_or(0)
}

/// How well the words are the whole of the name: both ways, so "queen" is not "mississippi queen".
fn same(typed: &[String], name: &[String]) -> u8 {
    if name.is_empty() { 0 } else { all(typed, name).min(all(name, typed)) }
}

fn is_cover(c: &Candidate, typed: &[String]) -> bool {
    let text = format!("{} {} {}", c.title, c.album, c.by).to_lowercase();
    let seen = words(&text);
    COVERS.iter().any(|w| seen.iter().any(|s| s == w) && !typed.iter().any(|t| t == w))
        || COVER_PHRASES.iter().any(|p| text.contains(p) && !typed.join(" ").contains(p))
}

/// What a result is worth for the words typed: 0 nothing, 100 a source's best, 120 the artist and the title
/// typed together.
pub fn score(query: &str, c: &Candidate) -> i32 {
    let typed = words(query);
    if typed.is_empty() {
        return 0;
    }
    let (title, base, by, album) = (words(&c.title), words(core(&c.title)), words(&c.by), words(&c.album));
    let song = c.kind == Kind::Song;
    let mut worth;
    if c.kind == Kind::Artist {
        worth = match same(&typed, &title) { 2 => 100, 1 => 70, _ => 0 };
    } else {
        // The artist and the title typed together, in any order: every word is the title's or the artist's,
        // the whole title is there, and the artist is named.
        let named = by.iter().any(|b| level(b, &typed) > 0);
        let pool: Vec<String> = base.iter().chain(&by).cloned().collect();
        let together = if named && typed.len() > base.len() && !base.is_empty() { all(&typed, &pool).min(all(&base, &typed)) } else { 0 };
        let exact = same(&typed, &title).max(same(&typed, &base));
        let whole = same(&typed, &title) == 2;
        let rest = |full: i32| if song { full } else { full - 8 };
        worth = match together { 2 => rest(120), 1 => rest(100), _ => 0 }.max(match exact {
            2 if whole => rest(80),
            2 => rest(75),
            1 => rest(72),
            _ => 0,
        });
        if worth == 0 {
            let pool: Vec<String> = title.iter().chain(&by).chain(&album).cloned().collect();
            worth = if title.starts_with(&typed) { 40 } else if all(&typed, &title) == 2 { 30 } else if all(&typed, &pool) == 2 { 15 } else { 0 };
        }
    }
    if c.top {
        worth += 100;
    }
    if worth > 0 && is_cover(c, &typed) {
        worth -= 70;
    }
    if c.library && worth > 0 {
        worth += 3;
    }
    worth
}

/// The best result and the groups, each by worth; what is worth the same keeps its place.
pub fn arrange(query: &str, found: &[Candidate]) -> Order {
    let worth: Vec<i32> = found.iter().map(|c| score(query, c)).collect();
    let mut by_worth: Vec<usize> = (0..found.len()).collect();
    by_worth.sort_by_key(|&i| std::cmp::Reverse(worth[i]));
    let best = by_worth.first().copied().filter(|&i| worth[i] >= BEST);
    let mut groups: [Vec<usize>; 4] = Default::default();
    for i in by_worth.into_iter().filter(|&i| Some(i) != best) {
        let at = match found[i].kind { Kind::Artist => 0, Kind::Song => 1, Kind::Album => 2, Kind::Playlist => 3 };
        groups[at].push(i);
    }
    Order { best, groups }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make(kind: Kind, title: &str, by: &str) -> Candidate {
        Candidate { kind, title: title.into(), by: by.into(), album: String::new(), top: false, library: false }
    }
    fn song(title: &str, by: &str) -> Candidate { make(Kind::Song, title, by) }

    #[test]
    fn the_whole_title_goes_before_one_that_holds_the_words() {
        let found = [song("Mississippi Queen Blues", "A"), song("Mississippi Queen", "B"), song("Queen", "C")];
        let order = arrange("mississippi queen", &found);
        assert_eq!((order.best, &order.groups[1][..]), (Some(1), &[0, 2][..]));
    }

    #[test]
    fn artist_and_title_typed_together_in_any_order_put_that_artists_song_first() {
        let found = [song("Mississippi Queen", "Tribute Band"), song("Mississippi Queen", "Mountain"), song("Mississippi Queen (Live)", "Mountain")];
        for typed in ["mountain mississippi queen", "mississippi queen mountain", "Mississippi Queen - Mountain"] {
            let order = arrange(typed, &found);
            assert_eq!(order.best, Some(1), "{typed}");
            assert_eq!(order.groups[1][0], 2, "{typed}: the live one next, the band last");
        }
    }

    #[test]
    fn covers_tributes_and_karaoke_stand_below_the_original_unless_asked_for() {
        let found = [song("Mississippi Queen (Karaoke Version)", "Hit Factory"), song("Mississippi Queen", "Mountain")];
        assert_eq!(arrange("mississippi queen", &found).best, Some(1));
        let asked = arrange("mississippi queen karaoke", &found);
        assert_eq!(asked.groups[1][0], 0, "typed, it is what was meant");
    }

    #[test]
    fn what_a_source_calls_its_best_is_first_unless_it_is_a_cover() {
        let mut top = make(Kind::Album, "Mountain Tribute", "Cover Band");
        top.top = true;
        let found = [song("Mississippi Queen", "Mountain"), top];
        assert_eq!(arrange("mississippi queen", &found).best, Some(0), "a tribute album does not win by being called top");
        let mut top = song("Nantucket Sleighride", "Mountain");
        top.top = true;
        assert_eq!(arrange("nantucket", &[song("Nantucket", "Z"), top]).best, Some(1));
    }

    #[test]
    fn one_wrong_letter_still_finds_the_name_a_little_lower() {
        let found = [song("Mississippi Queen", "Mountain"), song("Missing Queen", "Other")];
        let order = arrange("missisippi queen", &found);
        assert_eq!(order.best, Some(0));
        assert!(score("missisippi queen", &found[0]) < score("mississippi queen", &found[0]));
        assert!(near("mountian", "mountain") && !near("mount", "mountain") && !near("abc", "abd"));
    }

    #[test]
    fn an_artist_named_as_typed_is_the_best_and_a_record_never_beats_a_song_of_the_same_name() {
        let found = [make(Kind::Album, "Mountain", "Mountain"), make(Kind::Artist, "Mountain", ""), song("Mountain", "X")];
        let order = arrange("mountain", &found);
        assert_eq!(order.best, Some(1));
        assert_eq!((order.groups[1].clone(), order.groups[2].clone()), (vec![2], vec![0]));
    }

    #[test]
    fn nothing_is_lost_and_equal_worth_keeps_its_order() {
        let found: Vec<Candidate> = (0..9).map(|n| song(&format!("Blue {n}"), "A")).collect();
        let order = arrange("blue", &found);
        let mut seen: Vec<usize> = order.groups.iter().flatten().copied().chain(order.best).collect();
        assert_eq!(order.best, None, "a title that only holds the word is not a best result");
        assert_eq!(order.groups[1], (0..9).collect::<Vec<_>>());
        seen.sort_unstable();
        assert_eq!(seen, (0..9).collect::<Vec<_>>());
        assert_eq!(arrange("", &found).best, None);
    }
}
