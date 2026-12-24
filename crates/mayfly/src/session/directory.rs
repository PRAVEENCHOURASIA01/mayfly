use std::env;
use std::fs::{self, DirBuilder};
use std::io;
use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::trouble;
use crate::vm::Role;

const PREFIX: &str = "mayfly-";
const NAME_DIGITS: usize = 16;
const LONGEST_NAME: &str = "gateway-channel.sock";
const LONGEST_SOCKET_PATH: usize = 100;

#[derive(Debug, Error)]
pub enum DirectoryError {
    #[error("the private folder {path} could not be created: {source}")]
    Create { path: PathBuf, source: io::Error },
    #[error("the system did not provide random bytes: {0}")]
    Random(getrandom::Error),
    #[error("{0} is too long to hold a socket; set TMPDIR to a shorter path")]
    TooLong(PathBuf),
}

#[derive(Debug)]
pub struct SessionDirectory {
    path: PathBuf,
}

impl SessionDirectory {
    pub fn create() -> Result<Self, DirectoryError> {
        Self::create_at(Self::choose()?)
    }

    pub fn choose() -> Result<PathBuf, DirectoryError> {
        Self::choose_in(&runtime_parent())
    }

    fn choose_in(parent: &Path) -> Result<PathBuf, DirectoryError> {
        let mut seed = [0u8; 8];
        getrandom::fill(&mut seed).map_err(DirectoryError::Random)?;
        let path = parent.join(format!("{PREFIX}{:016x}", u64::from_le_bytes(seed)));
        if path.join(LONGEST_NAME).as_os_str().len() > LONGEST_SOCKET_PATH {
            return Err(DirectoryError::TooLong(path));
        }
        Ok(path)
    }

    pub fn create_at(path: PathBuf) -> Result<Self, DirectoryError> {
        match private_builder().create(&path) {
            Ok(()) => Ok(SessionDirectory { path }),
            Err(source) => Err(DirectoryError::Create { path, source }),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn link(&self) -> PathBuf {
        self.path.join("link.sock")
    }

    pub fn channel(&self, role: Role) -> PathBuf {
        self.path.join(format!("{role}-channel.sock"))
    }

    pub fn remote(&self) -> PathBuf {
        remote_socket(&self.path)
    }
}

impl Drop for SessionDirectory {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.path) {
            trouble::report(format_args!(
                "{} could not be removed: {error}",
                self.path.display()
            ));
        }
    }
}

pub fn remote_socket(folder: &Path) -> PathBuf {
    folder.join("remote.sock")
}

pub fn is_session_folder(path: &Path) -> bool {
    let named = path
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_prefix(PREFIX))
        .is_some_and(|rest| {
            rest.len() == NAME_DIGITS && rest.bytes().all(|byte| byte.is_ascii_hexdigit())
        });
    named && path.is_absolute() && fs::symlink_metadata(path).is_ok_and(|facts| facts.is_dir())
}

fn runtime_parent() -> PathBuf {
    env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|path| cfg!(target_os = "linux") && path.is_absolute() && path.is_dir())
        .unwrap_or_else(env::temp_dir)
}

#[cfg(unix)]
fn private_builder() -> DirBuilder {
    use std::os::unix::fs::DirBuilderExt;
    let mut builder = DirBuilder::new();
    builder.mode(0o700);
    builder
}

#[cfg(windows)]
fn private_builder() -> DirBuilder {
    DirBuilder::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directory_disappears_with_its_contents() {
        let directory = SessionDirectory::create().unwrap();
        let path = directory.path().to_owned();
        fs::write(path.join("file"), b"data").unwrap();
        drop(directory);
        assert!(!path.exists());
    }

    #[test]
    fn two_directories_never_share_a_name() {
        let first = SessionDirectory::create().unwrap();
        let second = SessionDirectory::create().unwrap();
        assert_ne!(first.path(), second.path());
    }

    #[cfg(unix)]
    #[test]
    fn only_the_owner_can_open_the_directory() {
        use std::os::unix::fs::PermissionsExt;
        let directory = SessionDirectory::create().unwrap();
        let mode = fs::metadata(directory.path()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }

    #[test]
    fn a_path_too_long_for_a_socket_is_refused() {
        let parent = PathBuf::from("/").join("a".repeat(LONGEST_SOCKET_PATH));
        assert!(matches!(
            SessionDirectory::choose_in(&parent),
            Err(DirectoryError::TooLong(_))
        ));
    }
}
