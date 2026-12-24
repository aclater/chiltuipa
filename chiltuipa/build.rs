// The commit that `chiltuipa --version` shows: CHILTUIPA_COMMIT when the
// package build sets it, else "unknown".
fn main() {
    println!("cargo:rerun-if-env-changed=CHILTUIPA_COMMIT");
    let commit = std::env::var("CHILTUIPA_COMMIT").ok().map(|c| c.trim().to_owned()).filter(|c| !c.is_empty()).unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=CHILTUIPA_COMMIT={commit}");
}
