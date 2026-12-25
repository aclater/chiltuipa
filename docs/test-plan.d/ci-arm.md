order: 140
risk: Tests pass only on x86-64
test: The sound-path and library-safety tests (`tests/sound_path.rs`, `tests/library_safety.rs`) on ARM64; the other tests run on x86-64 only
where: CI, `sound.yml` (x86-64 on pull requests; ARM64 too on main and manual runs)
state: exists (ARM64 runs in sound.yml; ci.yml is x86-64 only)
