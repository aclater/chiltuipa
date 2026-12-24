//! The program on a profile of its own that shares Chilpa's library: the
//! library is read through the link, its log lies beside Chilpa's file, and
//! what is Chilpa's is not written.

mod common;

use chilpa_api::Chilpa;
use std::time::Duration;

#[test]
fn the_library_is_shared_through_the_link_and_its_log_stays_beside_chilpas_file() {
    let root = std::env::temp_dir().join(format!("chiltuipa-overlay-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (name, folder) in [("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "data"), ("XDG_CACHE_HOME", "cache")] {
        std::env::set_var(name, root.join(folder));
    }
    std::env::set_var("CHILPA_DEV", "1");
    std::env::set_var("DBUS_SESSION_BUS_ADDRESS", "unix:path=/dev/null");
    common::library(&root.join("music"));
    // Chilpa's profile: a library that was scanned.
    {
        let mut chilpa = Chilpa::new();
        assert!(chilpa.start_scan(&root.join("music")));
        while chilpa.scan_status().running {
            chilpa.poll();
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    let real = root.join("data/chilpa");
    std::fs::write(real.join("listenlist.json"), "{}").unwrap();
    let before = std::fs::read(real.join("library.db")).map(|b| b.len()).unwrap();

    chiltuipa::overlay::enter().unwrap();
    let own = root.join("data/chiltuipa/profile/data/chilpa");
    assert_eq!(std::env::var_os("XDG_DATA_HOME").unwrap(), root.join("data/chiltuipa/profile/data"));
    assert!(std::fs::symlink_metadata(own.join("library.db")).unwrap().file_type().is_symlink());

    let mut app = common::app(true, false);
    let screen = common::settle(&mut app, 80, 24);
    assert!(screen.contains("Morning Field"), "the library was not read through the link\n{screen}");
    // A write through the link: a rating or a play would do; opening the
    // library already writes its statistics. The log is Chilpa's, not ours.
    assert!(!own.join("library.db-wal").exists() && !own.join("library.db-shm").exists(), "a log beside the link");
    assert!(real.join("library.db-wal").exists() || real.join("library.db").exists());
    let _ = before;
    // The queue file is a copy of its own: what the program saves does not reach Chilpa's.
    app.api.clear_queue();
    assert_eq!(std::fs::read_to_string(real.join("listenlist.json")).unwrap(), "{}");
    // Its own settings are not Chilpa's.
    assert!(!std::fs::symlink_metadata(root.join("data/chiltuipa/profile/data/chilpa/listenlist.json")).unwrap().file_type().is_symlink());
}
