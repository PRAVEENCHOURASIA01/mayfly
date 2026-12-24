use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use super::{ReleaseError, SerialNumber};

#[derive(Clone, Debug)]
pub struct History {
    path: PathBuf,
}

impl History {
    pub fn at(path: PathBuf) -> Self {
        History { path }
    }

    pub fn newest(&self) -> Result<Option<SerialNumber>, ReleaseError> {
        match fs::read_to_string(&self.path) {
            Ok(text) => text
                .trim()
                .parse()
                .map(|serial| Some(SerialNumber(serial)))
                .map_err(|_| self.unreadable(io::ErrorKind::InvalidData.into())),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(self.unreadable(error)),
        }
    }

    pub fn accept(&self, serial: SerialNumber) -> Result<(), ReleaseError> {
        if self.newest()?.is_some_and(|newest| newest >= serial) {
            return Ok(());
        }
        self.replace(serial).map_err(|source| ReleaseError::Write {
            path: self.path.clone(),
            source,
        })
    }

    fn replace(&self, serial: SerialNumber) -> io::Result<()> {
        let folder = self.path.parent().unwrap_or(Path::new("."));
        fs::create_dir_all(folder)?;
        let draft = self.path.with_extension("new");
        let mut file = fs::File::create(&draft)?;
        writeln!(file, "{serial}")?;
        file.sync_all()?;
        fs::rename(&draft, &self.path)
    }

    fn unreadable(&self, source: io::Error) -> ReleaseError {
        ReleaseError::Read {
            path: self.path.clone(),
            source,
        }
    }
}
