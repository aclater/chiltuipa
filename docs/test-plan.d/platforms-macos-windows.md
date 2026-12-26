order: 250
risk: A system other than Linux x86-64 does not build, start, play or end cleanly
test: `.github/workflows/platforms.yml`: build, every test, a start in a real terminal (tmux, pseudo-terminal, Windows console), a song to a file bit for bit, the window closed; `tests/windows_console.rs`
where: GitHub's macOS 15 (Apple silicon), Windows Server 2025 and Linux arm64 runners, on the branch for platforms; not on every pull request
state: partial
