type: Added
`chilpa-remote`, the messages and frames of the control protocol of the player process (#38): JSON
over length-prefixed frames, limits on frame, string, list and depth, the version rule, property
tests and fuzz targets. The envelope is provisional until the player process ships. The state
model and the mirror a window keeps (snapshot plus changes, stable item ids, stale answers, limits
on every value a peer sends) are in the same crate, with property tests and two more fuzz targets.
Nothing uses it yet (the socket and the player come in later changes).
