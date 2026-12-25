order: 130
risk: Our crates do not drop into Chilpa: they do not build or test in its workspace, break its dependency rules (`tools/lint/fast`), bring a licence or advisory its `cargo deny` refuses, put terminal code in a `chilpa-*` core crate, or touch a file the patches do not carry
test: `.github/scripts/drop-in.sh`: Chilpa at the pinned commit, our crates put in by `setup.sh`, `cargo test --locked` of each crate in Chilpa's tree, its lints, its `cargo deny` (only what our crates add), and a check that only the allowed files changed; then each crate alone
where: CI, advisory: on main, nightly and on pull requests that touch the crates, patches or the job, `drop-in.yml` (job `drop-in`)
state: exists; the generated lock patch is checked by `drop-in-lock.sh --check` in the same workflow
