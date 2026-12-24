order: 220
risk: A screen reader says nothing, or garbage, for a page or a key
test: `tests/screen_reader/run.sh`: Orca, speech-dispatcher writing to a file, a VTE terminal and AT-SPI in a rootless container; keys by `xdotool`, the spoken text and the terminal caret asserted for library, album, search, queue, help, command line, errors, settings and play ([screen-reader-bench.md](screen-reader-bench.md))
where: `screen-reader.yml`, nightly (not yet run on GitHub); by hand with `tests/screen_reader/run.sh`
state: partial: runs locally; known bugs ([#99](https://github.com/aclater/chiltuipa/issues/99), partly fixed, to [#103](https://github.com/aclater/chiltuipa/issues/103)) are marked and expected to fail
