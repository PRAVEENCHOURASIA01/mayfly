use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::thread;

use sha2::{Digest, Sha256};

use super::{
    FileEntry, History, MANIFEST_NAME, MachineFiles, Manifest, ReleaseError, SIGNATURE_NAME,
    TrustedKeys,
};

const LARGEST_TEXT_FILE: u64 = 64 * 1024;
const CHUNK: usize = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rollback {
    Refuse,
    AllowOnce,
}

#[derive(Clone, Debug)]
pub struct ImageStore {
    folder: PathBuf,
    architecture: String,
}

#[derive(Clone, Debug)]
pub struct VerifiedImages {
    manifest: Manifest,
    folder: PathBuf,
}

#[derive(Clone, Debug)]
pub struct VerifiedMachine {
    pub kernel: PathBuf,
    pub initrd: PathBuf,
    pub image: PathBuf,
    pub command_line: String,
}

impl ImageStore {
    pub fn new(folder: PathBuf, architecture: &str) -> Self {
        ImageStore {
            folder,
            architecture: architecture.to_owned(),
        }
    }

    pub fn verify(
        &self,
        keys: &TrustedKeys,
        history: &History,
        rollback: Rollback,
    ) -> Result<VerifiedImages, ReleaseError> {
        let images = self.check(keys, history, rollback)?;
        history.accept(images.manifest.serial)?;
        Ok(images)
    }

    pub fn check(
        &self,
        keys: &TrustedKeys,
        history: &History,
        rollback: Rollback,
    ) -> Result<VerifiedImages, ReleaseError> {
        let manifest = self.offered(keys, history, rollback)?;
        self.check_files(&manifest)?;
        Ok(VerifiedImages {
            manifest,
            folder: self.folder.clone(),
        })
    }

    pub fn offered(
        &self,
        keys: &TrustedKeys,
        history: &History,
        rollback: Rollback,
    ) -> Result<Manifest, ReleaseError> {
        let manifest = self.signed_manifest(keys)?;
        if manifest.architecture != self.architecture {
            return Err(ReleaseError::WrongArchitecture {
                found: manifest.architecture,
                wanted: self.architecture.clone(),
            });
        }
        if let Some(newest) = history.newest()?
            && newest > manifest.serial
            && rollback == Rollback::Refuse
        {
            return Err(ReleaseError::Older {
                offered: manifest.serial,
                newest,
            });
        }
        Ok(manifest)
    }

    pub fn signed_manifest(&self, keys: &TrustedKeys) -> Result<Manifest, ReleaseError> {
        let path = self.folder.join(MANIFEST_NAME);
        if !path.exists() {
            return Err(ReleaseError::Missing(self.folder.clone()));
        }
        let manifest = read_small(&path)?;
        let signature = read_small(&self.folder.join(SIGNATURE_NAME))?;
        keys.check(&manifest, &signature)?;
        Manifest::parse(&manifest)
    }

    fn check_files(&self, manifest: &Manifest) -> Result<(), ReleaseError> {
        thread::scope(|scope| {
            let checks: Vec<_> = manifest
                .files()
                .map(|file| {
                    (
                        file,
                        scope.spawn(|| file.check(&self.folder.join(&file.name))),
                    )
                })
                .collect();
            checks.into_iter().try_for_each(|(file, check)| {
                check
                    .join()
                    .unwrap_or_else(|_| Err(ReleaseError::Interrupted(file.name.clone())))
            })
        })
    }
}

impl VerifiedImages {
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    pub fn gateway(&self) -> VerifiedMachine {
        self.machine(&self.manifest.machines.gateway)
    }

    pub fn desktop(&self) -> VerifiedMachine {
        self.machine(&self.manifest.machines.desktop)
    }

    fn machine(&self, files: &MachineFiles) -> VerifiedMachine {
        VerifiedMachine {
            kernel: self.folder.join(&files.kernel.name),
            initrd: self.folder.join(&files.initrd.name),
            image: self.folder.join(&files.image.name),
            command_line: files.command_line.clone(),
        }
    }
}

fn read_small(path: &Path) -> Result<Vec<u8>, ReleaseError> {
    let failed = |source| ReleaseError::Read {
        path: path.to_owned(),
        source,
    };
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(failed)?
        .take(LARGEST_TEXT_FILE + 1)
        .read_to_end(&mut bytes)
        .map_err(failed)?;
    if bytes.len() as u64 > LARGEST_TEXT_FILE {
        return Err(ReleaseError::TooLarge(path.to_owned()));
    }
    Ok(bytes)
}

impl FileEntry {
    pub fn check(&self, path: &Path) -> Result<(), ReleaseError> {
        let failed = |source| ReleaseError::Read {
            path: path.to_owned(),
            source,
        };
        let found = fs::metadata(path).map_err(failed)?.len();
        if found != self.size {
            return Err(ReleaseError::WrongSize {
                name: self.name.clone(),
                found,
                wanted: self.size,
            });
        }
        if hash(path).map_err(failed)? != self.sha256 {
            return Err(ReleaseError::Damaged {
                name: self.name.clone(),
            });
        }
        Ok(())
    }
}

fn hash(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut chunk = vec![0; CHUNK];
    loop {
        let read = file.read(&mut chunk)?;
        if read == 0 {
            break;
        }
        hasher.update(&chunk[..read]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}
