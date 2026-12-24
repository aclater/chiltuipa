# A playlist from one song

`chilpa-mix` makes a list of songs that fit one song you pick (the seed), from your own library and your own listening, on your own computer. Nothing is sent anywhere. Music servers are not asked for "similar songs": songs that live on a server take part with their tags and history like all others. This page is the written rule. The crate has no screen yet; the key and the `:mix` command come in a later change ([#143](https://github.com/aclater/chiltuipa/issues/143)).

## What it reads

For each song: title, artist, album artist, album, genres, year, whether it is spoken or silent, whether you liked it, your rating (1 to 5), and how many hours ago it was last played. About the seed: how often each other song was played in the same sessions as the seed, and the artists a plug-in says are similar to the seed's artist (when you switched one on). Where the caller has no value, it leaves it empty, and that rule does not count.

Names are compared with case, spaces and punctuation ignored, so "AC/DC" and "ac dc" are one artist.

## The points

A song gets points for how it fits the seed. Whole numbers only.

| Rule | Points | Reason shown |
|---|---|---|
| Same artist (artist or album artist) | 30 | Same artist |
| Else an artist the plug-in calls similar | 25 | Similar artist |
| Shares a genre; 5 more for each further shared genre, up to 40 | 30 | Same genre (Jazz) |
| Played in the seed's sessions: 8 for each time, up to 3 times | 8 to 24 | Played together 3 times |
| Same year | 20 | Same year (1977) |
| Within 3 years | 15 | From 1979, within 3 years |
| Within 7 years | 10 | From 1983, within 7 years |
| Within 12 years | 5 | From 1987, within 12 years |
| Same album | 10 | Same album |

A song needs at least 25 points from these to be in the list. A year alone is therefore not enough, a genre alone is, and a song you always play after the seed is not enough by history alone (24) but is with one more fit. Then two small bonuses, only for songs that already fit: liked, 8 ("You liked it"); rated 4 or 5, 5 ("You rated it 5 of 5"). A song that fits by nothing is never chosen, whatever the bar.

## The list

1. The seed comes first, with the reason "The song you started from" (it can be left out).
2. The others follow, most points first. Equal points are ordered by song id, or, when the caller passes a variation number other than 0, by a fixed mixing of that number and the id: the same number gives the same order again, another number gives another order of equally good songs ("again").
3. Left out: spoken and silent tracks; songs played in the last 6 hours (changeable, 0 keeps all); songs the caller names to skip (for example the list you just saw); a second copy of a recording already in the list (same artist and title, whatever the album or edition); and, to keep the list varied, more than 2 songs of one artist or more than 1 of one album, the seed's own counted. Both caps can be changed or switched off.
4. The list ends at the length asked (25 by default, at most 1000). If fewer songs fit, it is shorter; it is never padded with songs that do not fit.

Every song in the list carries its reason as words in English and as data, so the terminal part can say it in your language and a screen reader reads title, artist and reason.

## Always the same

No clock, no network, no database, no randomness. The same library, seed and options give the same list on any machine. Duplicate song ids in the input count once.

## What it cannot do

It knows your music and your own listening, not what other people like: a library with few genres or years gives a plain list. Tempo, key, loudness and how a song sounds come in a later step. The tag rules are measured by a small test library of five groups that overlap on purpose (two share a genre, two share the years): from any seed, the whole list is of the seed's group, where chance is one in five and "same genre, shuffled" one in two for the two jazz groups. 100,000 songs are scored in well under a second in tests; the aim is 0.2 s in a release build.
