type: Added
CI job `drop-in` (advisory): our crates are copied into a clean Chilpa checkout at the pinned commit with `setup.sh`, built and tested there with Chilpa's own lints and `cargo deny` (only what our crates add), together and each crate alone. It runs on pushes to main, nightly, and on pull requests that touch the crates, patches or the job.
