//! Writes the synthetic library the tests use: `library FOLDER`.
//! The packaging proof plays from it.

#[path = "../tests/common/mod.rs"]
mod common;

fn main() {
    let folder = std::env::args_os().nth(1).expect("library FOLDER");
    common::library(std::path::Path::new(&folder));
}
