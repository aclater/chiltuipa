//! Writes the synthetic library the tests use: `library FOLDER [HOW MANY]`.
//! The packaging proof plays from it.

#[path = "../tests/common/mod.rs"]
mod common;

fn main() {
    let folder = std::env::args_os().nth(1).expect("library FOLDER");
    // `library FOLDER 40`: that many small albums instead, for a list longer than the window,
    // and a record with silent tracks.
    match std::env::args().nth(2).and_then(|many| many.parse().ok()) {
        Some(many) => {
            common::many(std::path::Path::new(&folder), many);
            common::silent(std::path::Path::new(&folder));
        }
        None => common::library(std::path::Path::new(&folder)),
    }
}
