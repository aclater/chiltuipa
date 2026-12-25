order: 352
risk: An album or playlist that a plugin found opens as an empty page, or stays empty when its songs come late, or when the source fails or has none; the songs land on another page the listener went to
test: `chiltuipa/tests/source_album.rs` against the real facade with a process plugin that answers the question for the songs late: the page says that it waits and names the source, the songs come by themselves with the cursor on the first (opened with Enter and with Right), a failing source and a source without songs are named in words, a page the listener left is not touched
where: CI (integration tests)
state: exists; the plugin sandbox must work where it runs (it skips outside CI when it does not); hits of the older plugin kinds and artists of a source are not covered
