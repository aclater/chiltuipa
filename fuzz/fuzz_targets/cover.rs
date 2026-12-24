//! Bytes as a cover, through the program's own cover path: the facade's
//! decoder, the resize and the cells.
#![no_main]

use chiltuipa::art::{make, Kind, Picture, Wish};
use chiltuipa::cells::{Depth, Shapes};
use libfuzzer_sys::fuzz_target;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

static NUMBER: AtomicU64 = AtomicU64::new(0);

fn folder() -> &'static std::path::PathBuf {
    static FOLDER: OnceLock<std::path::PathBuf> = OnceLock::new();
    FOLDER.get_or_init(|| {
        let root = std::env::temp_dir().join(format!("chiltuipa-fuzz-cover-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        for (name, sub) in [("XDG_CACHE_HOME", "cache"), ("XDG_DATA_HOME", "data"), ("XDG_CONFIG_HOME", "config")] {
            std::env::set_var(name, root.join(sub));
        }
        root
    })
}

fuzz_target!(|data: &[u8]| {
    let Some((head, bytes)) = data.split_at_checked(6) else { return };
    let root = folder();
    let n = NUMBER.fetch_add(1, Ordering::Relaxed);
    // A new name each time: the facade keeps what it made for a name and a date.
    let path = root.join(format!("cover-{n}"));
    std::fs::write(&path, bytes).unwrap();
    let kind = Kind::Cells {
        shapes: [Shapes::Octants, Shapes::Quadrants, Shapes::Halves][usize::from(head[0]) % 3],
        depth: if head[1] % 2 == 0 { Depth::True } else { Depth::Indexed },
        cell: (u16::from(head[2] % 30) + 1, u16::from(head[3] % 60) + 1),
    };
    let wish = Wish { path: path.to_string_lossy().into_owned(), columns: u16::from(head[4] % 80) + 1, rows: u16::from(head[5] % 40) + 1 };
    if let Some(Picture::Cells(cells)) = make(&kind, &wish) {
        assert!(cells.columns <= wish.columns && cells.rows <= wish.rows);
    }
    let _ = std::fs::remove_file(path);
    // Covers made by the facade are never wanted again here.
    if n % 512 == 511 {
        let _ = std::fs::remove_dir_all(root.join("cache"));
    }
});
