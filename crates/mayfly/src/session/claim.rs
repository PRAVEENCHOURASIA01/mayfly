use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::process;

use serde::{Deserialize, Serialize};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use thiserror::Error;

use super::directory::is_session_folder;
use crate::home::{Home, HomeError};
use crate::release::swap;
use crate::trouble;

#[derive(Debug, Error)]
pub enum ClaimError {
    #[error(transparent)]
    Home(#[from] HomeError),
    #[error("a session is already running")]
    Busy,
    #[error("{path} could not be used: {source}")]
    File { path: PathBuf, source: io::Error },
    #[error("running programs could not be listed: {0}")]
    Processes(String),
}

#[derive(Debug, Serialize, Deserialize)]
struct Record {
    folder: PathBuf,
    supervisor: u32,
}

#[derive(Debug)]
pub struct Claim {
    home: Home,
    _lock: File,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Leftovers {
    pub machines: usize,
    pub folder: bool,
}

impl Claim {
    pub fn take(home: &Home) -> Result<(Self, Leftovers), ClaimError> {
        home.create()?;
        let lock = open_lock(home)?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Err(ClaimError::Busy),
            Err(TryLockError::Error(source)) => {
                return Err(ClaimError::File {
                    path: home.lock(),
                    source,
                });
            }
        }
        let claim = Claim {
            home: home.clone(),
            _lock: lock,
        };
        swap::recover(home).map_err(|source| ClaimError::File {
            path: home.images(),
            source,
        })?;
        let leftovers = claim.clear_leftovers()?;
        Ok((claim, leftovers))
    }

    pub fn record(&self, folder: &Path) -> Result<(), ClaimError> {
        let record = Record {
            folder: folder.to_owned(),
            supervisor: process::id(),
        };
        let path = self.home.record();
        let draft = path.with_extension("new");
        serde_json::to_vec(&record)
            .map_err(io::Error::from)
            .and_then(|text| fs::write(&draft, text))
            .and_then(|()| fs::rename(&draft, &path))
            .map_err(|source| ClaimError::File { path, source })
    }

    fn clear_leftovers(&self) -> Result<Leftovers, ClaimError> {
        let Some(record) = read(&self.home)? else {
            return Ok(Leftovers::default());
        };
        let mut leftovers = Leftovers::default();
        if is_session_folder(&record.folder) {
            leftovers.machines = kill_machines(&record.folder)?;
            match fs::remove_dir_all(&record.folder) {
                Ok(()) => leftovers.folder = true,
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(source) => {
                    return Err(ClaimError::File {
                        path: record.folder,
                        source,
                    });
                }
            }
        }
        self.forget()?;
        Ok(leftovers)
    }

    fn forget(&self) -> Result<(), ClaimError> {
        let path = self.home.record();
        match fs::remove_file(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(ClaimError::File {
                path,
                source: error,
            }),
            _ => Ok(()),
        }
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        if let Err(error) = self.forget() {
            trouble::report(error);
        }
    }
}

pub fn running_folder(home: &Home) -> Result<Option<PathBuf>, ClaimError> {
    if !home.lock().exists() {
        return Ok(None);
    }
    match open_lock(home)?.try_lock_shared() {
        Ok(()) => Ok(None),
        Err(TryLockError::WouldBlock) => Ok(read(home)?.map(|record| record.folder)),
        Err(TryLockError::Error(source)) => Err(ClaimError::File {
            path: home.lock(),
            source,
        }),
    }
}

pub fn stop_by_force(home: &Home) -> Result<bool, ClaimError> {
    let Some(record) = read(home)? else {
        return Ok(false);
    };
    if !is_session_folder(&record.folder) {
        return Ok(false);
    }
    Ok(kill_machines(&record.folder)? > 0)
}

fn open_lock(home: &Home) -> Result<File, ClaimError> {
    let path = home.lock();
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .map_err(|source| ClaimError::File { path, source })
}

fn read(home: &Home) -> Result<Option<Record>, ClaimError> {
    let path = home.record();
    match fs::read(&path) {
        Ok(text) => Ok(serde_json::from_slice(&text).ok()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(ClaimError::File { path, source }),
    }
}

fn kill_machines(folder: &Path) -> Result<usize, ClaimError> {
    let Some(folder) = folder.to_str() else {
        return Ok(0);
    };
    let mut system = System::new().map_err(|error| ClaimError::Processes(error.to_string()))?;
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always),
    );
    Ok(system
        .processes()
        .values()
        .filter(|process| process.thread_kind().is_none())
        .filter(|process| {
            let words = process.cmd();
            let is_qemu = words
                .first()
                .is_some_and(|program| program.to_string_lossy().contains("qemu-system-"));
            is_qemu
                && words
                    .iter()
                    .any(|word| word.to_string_lossy().contains(folder))
        })
        .filter(|process| process.kill())
        .count())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::SessionDirectory;

    fn home() -> (tempfolder::Temporary, Home) {
        let folder = tempfolder::Temporary::new();
        let home = Home::at(folder.path().join("home"));
        (folder, home)
    }

    mod tempfolder {
        use std::env;
        use std::fs;
        use std::path::{Path, PathBuf};

        pub struct Temporary(PathBuf);

        impl Temporary {
            pub fn new() -> Self {
                let mut seed = [0; 8];
                getrandom::fill(&mut seed).unwrap();
                let path = env::temp_dir().join(format!("mf-test-{:x}", u64::from_le_bytes(seed)));
                fs::create_dir(&path).unwrap();
                Temporary(path)
            }

            pub fn path(&self) -> &Path {
                &self.0
            }
        }

        impl Drop for Temporary {
            fn drop(&mut self) {
                fs::remove_dir_all(&self.0).unwrap();
            }
        }
    }

    #[test]
    fn a_second_session_is_refused_until_the_first_ends() {
        let (_folder, home) = home();
        let (first, _) = Claim::take(&home).unwrap();
        assert!(matches!(Claim::take(&home), Err(ClaimError::Busy)));
        drop(first);
        assert!(Claim::take(&home).is_ok());
    }

    #[test]
    fn a_running_session_can_be_found_and_an_ended_one_cannot() {
        let (_folder, home) = home();
        assert_eq!(running_folder(&home).unwrap(), None);
        let (claim, _) = Claim::take(&home).unwrap();
        let directory = SessionDirectory::create().unwrap();
        claim.record(directory.path()).unwrap();
        assert_eq!(
            running_folder(&home).unwrap().as_deref(),
            Some(directory.path())
        );
        drop(claim);
        assert_eq!(running_folder(&home).unwrap(), None);
        assert!(!home.record().exists());
    }

    #[test]
    fn a_crash_is_cleaned_up_by_the_next_session() {
        let (_folder, home) = home();
        let directory = SessionDirectory::create().unwrap();
        let path = directory.path().to_owned();
        let (claim, _) = Claim::take(&home).unwrap();
        claim.record(directory.path()).unwrap();
        let record = fs::read(home.record()).unwrap();
        drop(claim);
        std::mem::forget(directory);
        fs::write(home.record(), record).unwrap();

        let (_claim, leftovers) = Claim::take(&home).unwrap();
        assert!(leftovers.folder);
        assert!(!path.exists());
        assert!(!home.record().exists());
    }

    #[test]
    fn a_changed_record_cannot_delete_other_folders() {
        let (folder, home) = home();
        home.create().unwrap();
        let precious = folder.path().join("precious");
        fs::create_dir(&precious).unwrap();
        let record = Record {
            folder: precious.clone(),
            supervisor: 1,
        };
        fs::write(home.record(), serde_json::to_vec(&record).unwrap()).unwrap();
        Claim::take(&home).unwrap();
        assert!(precious.exists());
    }
}
