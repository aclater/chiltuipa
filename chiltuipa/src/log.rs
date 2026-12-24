//! Where the log goes, and how it is opened: in a folder of the user's own,
//! never by following a link somebody else planted.

use std::ffi::OsString;
use std::path::PathBuf;

/// The log's place for one user: the state folder, else the runtime folder.
/// None when neither is known; the program then does not log, and does not
/// fall back to a folder everybody can write to.
pub fn default_path(state: Option<OsString>, home: Option<OsString>, runtime: Option<OsString>) -> Option<PathBuf> {
    let absolute = |value: Option<OsString>| value.map(PathBuf::from).filter(|path| path.is_absolute());
    let base = absolute(state).or_else(|| absolute(home).map(|home| home.join(".local/state"))).or_else(|| absolute(runtime))?;
    Some(base.join("chiltuipa/chiltuipa.log"))
}

/// The log's place from the environment.
pub fn default_from_env() -> Option<PathBuf> {
    default_path(std::env::var_os("XDG_STATE_HOME"), std::env::var_os("HOME"), std::env::var_os("XDG_RUNTIME_DIR"))
}

#[cfg(unix)]
pub use unix::open;

/// Without links and owners to check, the file is simply opened.
#[cfg(not(unix))]
pub fn open(path: &std::path::Path, _own_folder: bool) -> std::io::Result<std::fs::File> {
    std::fs::OpenOptions::new().create(true).append(true).open(path)
}

#[cfg(unix)]
mod unix {
    use std::fs::{DirBuilder, File, Metadata, OpenOptions};
    use std::io::{Error, ErrorKind, Result};
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
    use std::path::Path;

    /// Opens the log for appending: the file is made with 0600, a link in its
    /// place is refused, and so is a file of somebody else. With `own_folder`
    /// (the default place) the folder is made 0700 when this creates it, and
    /// must not be a link, nor somebody else's, nor open to writing by others.
    pub fn open(path: &Path, own_folder: bool) -> Result<File> {
        // SAFETY: no arguments, cannot fail.
        let me = unsafe { libc::geteuid() };
        let folder = path.parent().filter(|folder| !folder.as_os_str().is_empty());
        if let (true, Some(folder)) = (own_folder, folder) {
            if let Some(base) = folder.parent() {
                std::fs::create_dir_all(base)?;
            }
            match DirBuilder::new().mode(0o700).create(folder) {
                Err(why) if why.kind() != ErrorKind::AlreadyExists => return Err(why),
                _ => {}
            }
            // A link here is a folder somebody else may have chosen.
            let meta = std::fs::symlink_metadata(folder)?;
            if !meta.is_dir() || !mine(&meta, me) || meta.mode() & 0o022 != 0 {
                return Err(Error::new(ErrorKind::PermissionDenied, "its folder is not a private folder of this user"));
            }
        }
        if let (false, Some(folder)) = (own_folder, folder) {
            std::fs::create_dir_all(folder)?;
        }
        let file = OpenOptions::new().create(true).append(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(path)?;
        let meta = file.metadata()?;
        if meta.is_file() && !mine(&meta, me) {
            return Err(Error::new(ErrorKind::PermissionDenied, "it is a file of somebody else"));
        }
        Ok(file)
    }

    fn mine(meta: &Metadata, me: u32) -> bool {
        meta.uid() == me
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn os(text: &str) -> Option<OsString> {
        Some(text.into())
    }

    #[test]
    fn it_prefers_the_state_folder_then_home_then_the_runtime_folder() {
        assert_eq!(default_path(os("/s"), os("/h"), os("/r")), Some("/s/chiltuipa/chiltuipa.log".into()));
        assert_eq!(default_path(None, os("/h"), os("/r")), Some("/h/.local/state/chiltuipa/chiltuipa.log".into()));
        assert_eq!(default_path(os("relative"), None, os("/r")), Some("/r/chiltuipa/chiltuipa.log".into()));
    }

    #[test]
    fn it_has_no_place_to_log_to_when_nothing_of_the_user_is_known() {
        assert_eq!(default_path(None, None, None), None);
        assert_eq!(default_path(os("a"), os("b"), os("c")), None);
    }
}
