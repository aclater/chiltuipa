order: 110
risk: Lint, documentation, minimum Rust version, dependency advisories, licences and sources
test: clippy, rustdoc, `cargo deny`, workflow linters
where: CI on every pull request
state: exists (runs in `ci.yml`; also daily)
