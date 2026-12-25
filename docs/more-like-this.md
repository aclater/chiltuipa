# A playlist from one song

`chilpa-mix` makes a list of songs that fit one song you pick (the seed), from your own library and your own listening, on your own computer. Nothing is sent anywhere. Music servers are not asked for "similar songs": songs that live on a server take part with their tags and history like all others. This page is the written rule and what was measured. The page that shows it is called Song Swarm (`R` or `:swarm`, see the [guide](guide.md#song-swarm), [#143](https://github.com/chiltuipa/chiltuipa/issues/143)).

## What it reads

For each song: title, artist, album artist, album, genres, year, composers, label, whether it is spoken, silent or a fragment, whether you liked it, your rating (1 to 5), and how many hours ago it was last played. About the seed: how often each other song was played in the same sessions, and the artists a plug-in says are similar to the seed's artist (when you switched one on). Where the caller has no value, it leaves it empty, and that rule does not count.

Names are compared with case, spaces, punctuation and a leading "The" ignored. "A feat. B" is by A and by B. "A & The Band", "A, B" and "A Quintet" are A, when the library also has A alone. "Various Artists" is no artist. Of one tag the first 256 letters are read, of one field the first 32 names, of one artist the 32 genres most of its songs carry. Tags that say nothing ("Other", "Unknown") are no genre.

## The points

| Rule | Points | Reason shown |
|---|---|---|
| Genres: 1000 times how near the genres of the two songs are, 0 to 1 | up to 1000 | Same genre (Punk): the seed or its artist has it too / Related genre (Ska) / Artist plays Punk |
| An artist the plug-in calls similar | 500 | Similar artist |
| The two artists are on one album (a compilation, a soundtrack); more albums and smaller ones count more | up to 500 | Artists share an album (its name) |
| Played in the seed's sessions: 120 for each time, up to 3 times | up to 360 | Played together 3 times (or: once) |
| Same artist (then not the two rows above on artists and not the composer) | 300 | Same artist |
| Year: 300 for the same one, half of it 8 years apart, less further apart | up to 300 | Same year (1977) / From 1979 / From around 1979, when only the artist's other songs have a year |
| Same composer, unless it is one that a fiftieth of the library has | 150 | Same composer (name) |
| Same label | 100 | Same label (name) |

How near genres are:
- A genre that few artists have counts more than one that many have. "Rock" on half the library says little.
- A song's genres are its own tags (0.4) and what the other songs of its artist carry (0.6). So a song without a genre tag still has one, and "Rock" on a ska band's song still finds ska.
- Genres that the same artists of this library have are related, at 0.4 of the weight.
- Where both genres are known and less than 0.1 near, the year gives nothing: the same year is no fit for a reggae and a metal song.

A song needs at least 150 points from these. Then come small additions for songs that already fit: up to 200 for an artist of whom you have many albums, 100 for a song you liked, 60 for one you rated 4 or 5. A song that fits by nothing is never chosen. At most two reasons are shown, the strongest first, then likes and ratings.

## The list

1. The seed comes first, with the reason "The song you started from" (it can be left out).
2. The others follow, most points first, but no artist twice in a row while another one is left. Equal points are ordered by a fixed mixing of the ids, not by the alphabet.
3. "Again": the caller passes another variation number. It moves every song by up to 150 points, so other songs that fit as well come in. The same number gives the same list.
4. Left out: spoken and silent tracks and those under 40 seconds; songs played in the last 6 hours (changeable, 0 keeps all); songs the caller names to skip; the same song again, whatever the album or edition ("Song", "Song (2009 Remaster)", "Song - Live"); Christmas music, known by genre or title, unless the seed is Christmas music, and then nothing else; and more than 2 songs of one artist or more than 1 of one album, the seed's own counted. Both limits can be changed or switched off.
5. When too few songs fit, up to three times these two limits are allowed rather than a short list (can be switched off). Songs that share only the year with a seed whose genre is known come after that.
6. The list ends at the length asked for (25 by default, 1000 at most) or when nothing more fits.

## A list that goes on

`Endless` gives some songs at a time. They fit the song it started with and, in turns, the last songs that were listened to (four at most), so it drifts slowly. What is like one of the last 16 skipped songs loses half the points it has with that song. No song, and no other edition of it, comes twice within 500 chosen ones, or within three quarters of the songs that may come when the library has fewer; no artist comes twice within ten. When nothing near is left, songs from further away come, with that as the reason; only when even those are used up may an artist come sooner. What it keeps is bounded: 500 songs, 4 heard, 16 skipped.

## What was measured

The tables here are measurements made once, on a private library and with answers of ListenBrainz; they cannot be repeated from this repository. What can be repeated is `tests/quality.rs`, at the end of the first part.

On a copy of one real library: 93,263 songs of 3,767 artists, 197 genres, 79 % of the songs with a genre (39 % with "Rock"), 92 % with a year, no listening history. The weights were chosen with one half of the seeds; these numbers are from the other half. Lists of 24 songs under the same limits.

| Way to make the list | Own neighbours | Genre, hidden | Places filled |
|---|---|---|---|
| Chance | 0.03 | 0.14 | 24.0 |
| Same genre, shuffled | 0.08 | 0.13 | 18.2 |
| First version of this score (same genre, near year, fixed points) | 0.08 | 0.19 | 19.1 |
| **This score** | **0.14** | **0.45** | **24.0** |

- **Own neighbours**: for 88 songs of 11 well-known artists, the share of the list by the 30 artists that ListenBrainz calls nearest to the seed's artist, less the same share for the neighbours of the other artists. Without that second part the measure is worthless: a list of simply the most collected artists then scores best of all.
- **Genre, hidden**: for 111 songs of as many artists, all genre tags of the seed's artist are taken away; the share of the list that has one of the hidden genres.
- Reading lists found what the numbers do not show: one person under four spellings, and songs that only shared the year. The rules against both cost 0.01 of the first measure, less than it can tell apart with 11 artists.
- Likes, ratings and "played together" could not be measured without a history. Their points are careful guesses.
- The limits of 32 genres and names for a song, 32 genres for an artist and 256 characters for a text came after this measurement, and the numbers were not taken again.
- **Time**, 100,000 songs, release build: about 0.2 seconds to read the library once, 3 milliseconds for each list.

**What the tests hold**: `tests/quality.rs` makes the same comparison on a made-up library with the same faults (chance 0.08, same genre 0.24, this score 0.83 of the places from the seed's scene) and fails below 0.78 or below twice "same genre". `tests/scale.rs` has wide limits only, because tests run unoptimised on shared machines; it prints the times.

**By sound**: 493 songs of 15 genres, 60 seconds from the middle of each; timbre (mel bands), spectral contrast, chroma and rhythm, all from published papers. Nearest 10 songs by other artists.

| | Same genre | ListenBrainz neighbours |
|---|---|---|
| Chance | 0.11 | 0.13 |
| What `chilpa-analysis` gives (tempo, beat, level) | 0.15 | 0.16 |
| All sound features | 0.25 | 0.22 |
| Year only | 0.17 | 0.20 |
| Year and sound | 0.25 | 0.25 |
| Genre and year | (is the truth) | 0.37 |
| Genre, year and sound | (is the truth) | 0.33 to 0.36 |

So sound helps where a song has no genre, and adds nothing where it has one. In that library 5 % of the songs have no genre even through their artist. Reading and decoding took about 0.8 seconds a song from a network disk, the features 0.03. It is therefore a later step, for those songs only.

## What it does not do

It does not know what other listeners like, and cannot tell a genre the tags do not name. It does not listen to the sound, and it reads no files and asks no server or database. Nothing is stored. It keeps no list of songs or artists that must never come, but asks one, if the caller has it (`Allow`).

What the crate can use and the page does not give it yet, because the interface of Chilpa does not pass it on: when a song was last played (so songs of the last 6 hours are **not** left out), what was played in the same session, the label and the album artist. Similar artists need a plug-in that does not exist yet.
