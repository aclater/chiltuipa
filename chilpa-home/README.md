# chilpa-home

The data of the home page: which sections it has, in which order and size, what to ask `chilpa-api` for each, and their rows as plain cards. No terminal code, no I/O, no Chilpa crate; the only dependency is `serde_json` (Chilpa's lock has it). Named like Chilpa's core crates so that Chilpa could take it as it is; it is not Chilpa's and is not published (`publish = false`).

## What chilpa-api offers at the pin (13cd9b4)

Chilpa's own Home is made of six sections of its own and the shelves plugins offer. `chilpa-api` has, for them:

- `Chilpa::home_section(kind, limit, revision, arrived)` for `recentlyPlayed`, `recentlyPlayedEverywhere`, `recentlyAdded` (rows `HomeRows::Albums`) and `mostPlayed` (`HomeRows::Tracks`): cached rows at once, a refresh later on a reader of its own, so a key press is never held up.
- `Chilpa::recently_listened_playlists(all_sources, limit)`: recent playlists as JSON text.
- `Chilpa::preference` and `remember_preference`: where the choice (`ui.home.sections`) and the sidebar layout (`navigation.sidebar`) are kept.

What it does not have: a recommendation section from a plugin as a call (Chilpa's Qt side reads plugin shelves through its own bridge, `chilpa-qt-sources`, not through `chilpa-api`), and no "Home" call that returns the page whole. So the sections, their order and their sizes are the part that lives in the frontend, and is here.

## What it does

- `parse` and `encode`: the choice as Chilpa writes it (`[{"id","enabled","size","mode"}]`), tolerant of anything else.
- `order(&choices) -> Vec<Section>`: the six sections in the order chosen (what the choice names first, then the rest in the default order), once each, with size, on or off, and cards or compact grid. Same rule as Chilpa's `SectionChoices.order`.
- `Section::request(default_rows) -> Request`: the call to make, with the limit (the size chosen, or the default).
- `choices(&sections, &kept)` and `move_section`: the choice after a change; entries for ids unknown here (a plugin shelf chosen in desktop Chilpa) are kept as they were, so the terminal frontend never drops them.
- `Rows`, `AlbumCard`, `TrackCard`, `PlaylistCard`, `playlists(text)`: plain cards; `compose` gives the shelves to draw: sections turned off, empty, or not arrived yet are left out.
- `View` (grid, columns, lines), `Views` (one per page, one key switches, text form `view.<page> = <view>`), `Start` (home, albums, the page left): the terminal frontend's own choices, kept in its own settings file.

## Where the choice comes from

The choice is Chilpa's: chiltuipa starts from the line `ui.home.sections` in Chilpa's settings file and shows what the desktop keeps, on every start. A line `ui.home.sections` that the user puts into chiltuipa's own settings file wins over it. Nothing is ever written into Chilpa's settings, and this program does not write the choice itself (the page only reads it). The line last copied is remembered in a comment line in chiltuipa's own file, which is how a copy is told from a line of the user's. Changes made in the desktop while chiltuipa runs show at the next start of chiltuipa.

## What it does not cover

- Plugin shelves and "what your services recommend": no call in `chilpa-api` gives them. They are left out here instead of invented; if the pin moves and offers one, it is added then.
- The sidebar and its choice (`navigation.sidebar`): its own crate.
- Fetching, caching, the refresh and the "arrived" callback: the terminal part, over `Chilpa::home_section`, which already does them.
- Drawing, covers, keys, mouse, and text the user reads (titles are msgids; the caller translates).
- Copying `chilpa_api::Album`, `TrackRow` and the playlists into the cards: the terminal part does it, because this crate does not depend on `chilpa-api`.

## How it is tested

`cargo test -p chilpa-home`: tables for the order of sections, parse and encode round trips and bad input, the requests asked, what `compose` leaves out, playlists JSON as the facade writes it, views and the first page.
