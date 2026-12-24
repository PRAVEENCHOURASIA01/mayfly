use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use thiserror::Error;

const OVERRIDE: &str = "MAYFLY_HOME";

#[derive(Debug, Error)]
pub enum HomeError {
    #[error("no home folder was found; set {OVERRIDE} to a folder of your own")]
    Unknown,
    #[error("{OVERRIDE} must be an absolute path")]
    Relative,
    #[error("{path} could not be created: {source}")]
    Create { path: PathBuf, source: io::Error },
}

#[derive(Clone, Debug)]
pub struct Home {
    root: PathBuf,
}

impl Home {
    pub fn locate() -> Result<Self, HomeError> {
        if let Some(chosen) = env::var_os(OVERRIDE) {
            let root = PathBuf::from(chosen);
            return if root.is_absolute() {
                Ok(Home { root })
            } else {
                Err(HomeError::Relative)
            };
        }
        default_parent()
            .filter(|parent| parent.is_absolute())
            .map(|parent| Home {
                root: parent.join("mayfly"),
            })
            .ok_or(HomeError::Unknown)
    }

    pub fn at(root: PathBuf) -> Self {
        Home { root }
    }

    pub fn create(&self) -> Result<(), HomeError> {
        private_folder(&self.root).map_err(|source| HomeError::Create {
            path: self.root.clone(),
            source,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn images(&self) -> PathBuf {
        self.root.join("images")
    }

    pub fn incoming(&self) -> PathBuf {
        self.root.join("images.new")
    }

    pub fn previous(&self) -> PathBuf {
        self.root.join("images.old")
    }

    pub fn incoming_program(&self) -> PathBuf {
        self.root.join("mayfly.new")
    }

    pub fn history(&self) -> PathBuf {
        self.root.join("history")
    }

    pub fn bridge(&self) -> PathBuf {
        self.root.join("bridge")
    }

    pub fn theme(&self) -> PathBuf {
        self.root.join("theme")
    }

    pub fn receipt(&self) -> PathBuf {
        self.root.join("receipt")
    }

    pub fn installed(&self) -> io::Result<Vec<PathBuf>> {
        match fs::read_to_string(self.receipt()) {
            Ok(text) => Ok(text
                .lines()
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .collect()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) => Err(error),
        }
    }

    pub fn lock(&self) -> PathBuf {
        self.root.join("session.lock")
    }

    pub fn record(&self) -> PathBuf {
        self.root.join("session.json")
    }
}

#[cfg(target_os = "macos")]
fn default_parent() -> Option<PathBuf> {
    env::home_dir().map(|home| home.join("Library").join("Application Support"))
}

#[cfg(target_os = "linux")]
fn default_parent() -> Option<PathBuf> {
    env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| env::home_dir().map(|home| home.join(".local").join("share")))
}

#[cfg(windows)]
fn default_parent() -> Option<PathBuf> {
    env::var_os("LOCALAPPDATA").map(PathBuf::from)
}

#[cfg(unix)]
fn private_folder(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
}

#[cfg(windows)]
fn private_folder(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)
}
