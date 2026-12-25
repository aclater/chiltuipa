type: Fixed
A search typed while a streaming service is still starting asks that service once more when it runs (#281).
order: 65
risk: A search typed right after the program starts never shows the streaming services' rows
test: `tests/source_late.rs` (a service that is ready two seconds late is asked once more and no more)
