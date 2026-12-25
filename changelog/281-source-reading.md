type: Fixed
A record of a streaming service whose songs are not read yet says that it is being read, and says that it is empty only after a second and a half (#281).
order: 66
risk: A record opened under load says "No songs in it: it is empty" before the service has answered
test: `tests/source_album.rs` (the right arrow and Enter open such a record; the first frame says it is read), run 20 times under two cores
