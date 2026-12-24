use std::env;
use std::fs::{self, DirBuilder};
use std::io;
use std::path::{Path, PathBuf};

use thiserror::Error;

const PREFIX: &str = "mayfly-";
const LONGEST_SOCKET_PATH: usize = 100;

#[derive(Debug, Error)]
pub enum DirectoryError {
    #[error("a private folder could not be created in {parent}: {source}")]
    Create { parent: PathBuf, source: io::Error },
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
        Self::create_in(&runtime_parent())
    }

    fn create_in(parent: &Path) -> Result<Self, DirectoryError> {
        let mut seed = [0u8; 8];
        getrandom::fill(&mut seed).map_err(DirectoryError::Random)?;
        let path = parent.join(format!("{PREFIX}{:016x}", u64::from_le_bytes(seed)));
        if path.join("link.sock").as_os_str().len() > LONGEST_SOCKET_PATH {
            return Err(DirectoryError::TooLong(path));
        }
        private_builder()
            .create(&path)
            .map_err(|source| DirectoryError::Create {
                parent: parent.to_owned(),
                source,
            })?;
        Ok(SessionDirectory { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn link(&self) -> PathBuf {
        self.path.join("link.sock")
    }
}

impl Drop for SessionDirectory {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.path) {
            eprintln!(
                "mayfly: {} could not be removed: {error}",
                self.path.display()
            );
        }
    }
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
            SessionDirectory::create_in(&parent),
            Err(DirectoryError::TooLong(_))
        ));
    }
}
