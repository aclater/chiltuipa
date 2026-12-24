type: Changed
CodeQL: pull requests that change no Rust file, manifest, lock file, patch, CodeQL config or workflow skip the Rust analysis; the required check `analyze (rust)` still reports. Pushes to main and the weekly run analyse everything.
