//! The order of a search page: the best result, then a few of each kind.
//!
//! Invariants: the order depends only on the words typed and on what each result says of itself, never on
//! the clock or on chance; results of the same worth keep the order they came in (the library's first); a
//! result is in exactly one place, the best one in no group; nothing is dropped.

pub mod query;
pub use query::{close, mend, meant, parse, Field, Parsed, WORDS};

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
/// Whole phrases of a TITLE that say a recording is not the original, unless they were typed. Words alone
/// ("cover", "quartet", "lullaby") are not here: Kronos Quartet and "Cover Me" are what they say.
const COVER_PHRASES: [&str; 9] = ["karaoke", "tribute to", "in the style of", "cover version", "made famous", "originally performed", "backing track", "rendition of", "as made popular"];
/// What the end of a title adds to the original: the studio recording goes first unless one of these was typed.
const VARIANTS: [&str; 4] = ["live", "remaster", "demo", "acoustic"];
/// The most of a text that is looked at; a source can send anything.
pub const LONGEST: usize = 512;

/// Words of a text: lower case, letters and digits only.
pub fn words(text: &str) -> Vec<String> {
    text.chars().take(LONGEST).collect::<String>().to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_owned).collect()
}

/// Whether a typed word is at the start of a word of the name. A script written without spaces (Japanese, Chinese)
/// has no word starts inside its run of letters, so there the word may be anywhere in it.
fn word_in(typed: &str, name: &[String]) -> bool {
    let unspaced = typed.chars().any(|c| matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}'));
    name.iter().any(|n| if unspaced { n.contains(typed) } else { n.starts_with(typed) })
}

/// The words of a search, read once, to be held against many names (a thousand playlists on a key).
pub struct NameQuery(Vec<String>);

impl NameQuery {
    pub fn new(query: &str) -> NameQuery {
        NameQuery(words(query))
    }

    /// No word was typed (only spaces, hyphens or nothing).
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// What a name is worth for the words typed, for a playlist: 72 when the words are the whole name, 45 when
    /// each begins the word of the name in its place, 30 when each begins some word of it, 0 when one does not.
    /// Hyphens, spaces and case do not count; no letter is guessed (a playlist is looked for by what it is called).
    pub fn worth(&self, name: &str) -> i32 {
        let typed = &self.0;
        // A word that is nowhere in the name settles it, before the name is cut into words (most names fail here).
        let lower = name.chars().take(LONGEST).collect::<String>().to_lowercase();
        if typed.iter().any(|t| !lower.contains(t.as_str())) {
            return 0;
        }
        let title = words(name);
        if typed.is_empty() || title.is_empty() || !typed.iter().all(|t| word_in(t, &title)) {
            return 0;
        }
        if *typed == title {
            72
        } else if typed.len() <= title.len() && typed.iter().zip(&title).all(|(t, n)| n.starts_with(t.as_str())) {
            45
        } else {
            30
        }
    }

    /// Whether the words typed are in the name: all of them, each at the start of a word of it.
    pub fn matches(&self, name: &str) -> bool {
        self.worth(name) > 0
    }
}

/// See [`NameQuery::worth`].
pub fn name_worth(query: &str, name: &str) -> i32 {
    NameQuery::new(query).worth(name)
}

/// See [`NameQuery::matches`].
pub fn name_matches(query: &str, name: &str) -> bool {
    NameQuery::new(query).matches(name)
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

/// The title (and only the title) holds a phrase of a cover that was not typed. A row of the listener's own
/// library is never held for one.
fn is_cover(c: &Candidate, typed: &[String]) -> bool {
    let title = c.title.to_lowercase();
    let typed = typed.join(" ");
    !c.library && COVER_PHRASES.iter().any(|p| title.contains(p) && !typed.contains(p))
}

/// The end of the title says live, remastered, a demo: below the studio recording.
fn is_variant(c: &Candidate, typed: &[String]) -> bool {
    let added = c.title.get(core(&c.title).len()..).unwrap_or_default();
    let seen = words(added);
    VARIANTS.iter().any(|v| seen.iter().any(|s| s.starts_with(v)) && !typed.iter().any(|t| t.starts_with(v)))
}

/// What a result is worth for the words typed: 0 nothing, 100 a source's best, 120 the artist and the title
/// typed together.
pub fn score(query: &str, c: &Candidate) -> i32 {
    let typed = words(query);
    if typed.is_empty() {
        return 0;
    }
    if c.kind == Kind::Playlist {
        return name_worth(query, &c.title);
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
    // A source's best counts when what was typed is in the title and the artist; a best of another artist
    // than the one typed does not beat the exact artist and title.
    let says: Vec<String> = title.iter().chain(&by).cloned().collect();
    if c.top && worth >= 40 && all(&typed, &says) == 2 {
        worth += 50;
    }
    if worth > 0 && is_cover(c, &typed) {
        worth -= 70;
    }
    if worth > 0 && is_variant(c, &typed) {
        // More than a source's best is worth, so a "best" that is the live version does not beat the studio one.
        worth = (worth - 60).max(1);
    }
    if c.library && worth > 0 {
        worth += 3;
    }
    worth
}

/// What the rows of the answer say together about who holds a title (#266). A song that many records carry
/// under one artist (the studio recording, the best-of, the live one, the remaster) is that artist's; a
/// name that holds it once is a cover band or a namesake. A row that is the title typed gets 6 for each
/// other row of its artist with the same title, up to 24, and 10 more when the library knows the artist.
/// It never beats an artist typed with the title (120), nor a source's best (+50) of a title typed.
pub fn crowd(query: &str, found: &[Candidate]) -> Vec<i32> {
    let typed = words(query);
    let mut bonus = vec![0; found.len()];
    if typed.is_empty() {
        return bonus;
    }
    let exact = |c: &Candidate| matches!(c.kind, Kind::Song | Kind::Album) && !c.by.is_empty() && same(&typed, &words(core(&c.title))) == 2 && !is_cover(c, &typed);
    let artist = |c: &Candidate| words(&c.by).join(" ");
    let known: Vec<String> = found.iter().filter(|c| c.library).map(|c| if c.kind == Kind::Artist { words(&c.title).join(" ") } else { artist(c) }).collect();
    let mut seen: Vec<(String, String)> = Vec::new();
    for c in found.iter().filter(|c| exact(c)) {
        let key = (artist(c), format!("{}|{}", words(&c.title).join(" "), words(&c.album).join(" ")));
        if !seen.contains(&key) {
            seen.push(key);
        }
    }
    for (i, c) in found.iter().enumerate().filter(|(_, c)| exact(c)) {
        let who = artist(c);
        let others = seen.iter().filter(|(a, _)| *a == who).count().saturating_sub(1).min(4) as i32;
        bonus[i] = others * 6 + if known.contains(&who) { 10 } else { 0 };
    }
    bonus
}

/// What names one recording whatever record it is on: the artist and the title without "(Live)" or "Remastered" in brackets.
pub fn recording(c: &Candidate) -> String {
    format!("{}|{}", words(&c.by).join(" "), words(core(&c.title)).join(" "))
}

/// The order for a worth of each row that the caller gives (a line with keywords in it); the rows that say
/// together who holds the title count as in `arrange`, for the words `crowd_for`.
pub fn arrange_for(crowd_for: &str, found: &[Candidate], worth_of: impl Fn(&Candidate) -> i32) -> Order {
    let more = crowd(crowd_for, found);
    arrange_by(found, |i| { let s = worth_of(&found[i]); if s >= 72 { s + more[i] } else { s } })
}

/// The best result and the groups, each by worth; what is worth the same keeps its place.
pub fn arrange(query: &str, found: &[Candidate]) -> Order {
    let more = crowd(query, found);
    arrange_by(found, |i| { let s = score(query, &found[i]); if s >= 72 { s + more[i] } else { s } })
}

/// The same without what the rows say together: how #272 ordered, for the measure.
pub fn arrange_alone(query: &str, found: &[Candidate]) -> Order {
    arrange_by(found, |i| score(query, &found[i]))
}

/// The order for a worth given to each row (by its place in `found`).
pub fn arrange_by(found: &[Candidate], worth_of: impl Fn(usize) -> i32) -> Order {
    let worth: Vec<i32> = (0..found.len()).map(worth_of).collect();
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
    fn a_name_that_holds_cover_or_quartet_is_not_a_cover_and_a_library_row_is_never_held_for_one() {
        let found = [song("Cover Me", "Bruce Springsteen"), make(Kind::Artist, "Kronos Quartet", ""), song("Lullaby", "Billy Joel")];
        assert_eq!(arrange("cover me", &found).best, Some(0));
        assert_eq!(arrange("kronos quartet", &found).best, Some(1));
        assert_eq!(arrange("lullaby", &found).best, Some(2));
        let mut own = song("Yesterday (Karaoke Version)", "Home Recording");
        own.library = true;
        assert!(score("yesterday", &own) > 0 && score("yesterday", &own) >= score("yesterday", &song("Yesterday (Karaoke Version)", "X")) + 70);
        assert!(score("yesterday", &song("Yesterday - tribute to the Beatles", "X")) < score("yesterday", &song("Yesterday", "X")));
    }

    #[test]
    fn the_studio_recording_goes_before_live_and_remastered_unless_live_was_typed() {
        let found = [song("Hurt (Live)", "Johnny Cash"), song("Hurt [2009 Remaster]", "Johnny Cash"), song("Hurt", "Johnny Cash")];
        assert_eq!(arrange("hurt", &found).best, Some(2));
        assert_eq!(arrange("hurt live", &found).best, Some(0));
    }

    #[test]
    fn a_wrong_best_of_the_source_does_not_beat_the_exact_artist_and_title() {
        let mut wrong = song("Mountain Mississippi Queen Blues Part 2", "Hit Factory");
        wrong.top = true;
        let found = [wrong, song("Mississippi Queen", "Mountain")];
        assert_eq!(arrange("mountain mississippi queen", &found).best, Some(1));
    }

    fn playlist(name: &str) -> Candidate { make(Kind::Playlist, name, "") }

    #[test]
    fn a_playlist_is_found_by_words_that_begin_the_words_of_its_name_whatever_the_hyphens_and_the_case() {
        let found = [playlist("Lo-Fi Hip-Hop Beats to Study To"), playlist("Hip Hop Classics"), playlist("Loft Jazz")];
        assert_eq!(found.iter().map(|c| score("lo fi hip hop", c) > 0).collect::<Vec<_>>(), [true, false, false], "all words, each at the start of a word of the name");
        assert!(name_matches("LO-FI hi", "lo-fi hip-hop") && name_matches("hop hip", "Lo-Fi Hip-Hop"));
        assert!(!name_matches("fi hips", "Lo-Fi Hip-Hop") && !name_matches("", "x") && !name_matches("ip", "Hip"));
        assert_eq!(arrange("lo", &found).groups[3], vec![0, 2, 1], "a beginning of a word counts: the matches come first, in the order kept");
    }

    #[test]
    fn the_exact_name_of_a_playlist_is_the_best_unless_a_song_or_an_album_has_the_same_name() {
        let found = [song("Road Trip Mix", "A"), playlist("Road Trip"), playlist("Road Trip Mix"), playlist("Road Trip Mix 2")];
        assert_eq!(arrange("road trip", &found).best, Some(1));
        assert_eq!(arrange("road trip mix", &found).best, Some(0), "the song of the same name goes first");
        let found = [make(Kind::Album, "Road Trip Mix", "B"), playlist("Road Trip Mix")];
        assert_eq!(arrange("road trip mix", &found).best, Some(0), "so does an album, the playlists coming last");
        let mut own = make(Kind::Album, "Road Trip Mix", "B");
        own.library = true;
        assert_eq!(arrange("road trip mix", &[playlist("Road Trip Mix"), own]).best, Some(1), "and one of the library even before it");
        assert_eq!(arrange("road trip mix", &[playlist("Road Trip Mix (Live)")]).groups[3], vec![0], "a playlist is not held for \"live\"");
    }

    #[test]
    fn names_in_japanese_are_found_by_a_part_and_a_thousand_names_are_fast() {
        assert!(name_matches("ヒップホップ", "ローファイ ヒップホップ 作業用"));
        assert!(name_matches("ファイヒップ", "ローファイヒップホップ"), "no spaces in the script: a part of the run counts");
        assert!(!name_matches("ジャズ", "ローファイヒップホップ"));
        let names: Vec<String> = (0..1000).map(|n| format!("Mix {n} - Lo-Fi Hip-Hop 日本語 {}", "x".repeat(n % 40))).collect();
        let start = std::time::Instant::now();
        let query = NameQuery::new("lo fi hip 99");
        let n = names.iter().filter(|name| query.matches(name)).count();
        assert!(start.elapsed() < std::time::Duration::from_millis(5), "{:?}", start.elapsed());
        assert_eq!(n, 11, "Mix 99 and Mix 990 to 999");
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
