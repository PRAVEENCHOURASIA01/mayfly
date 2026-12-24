mod curl;
mod program;

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use thiserror::Error;

pub use curl::Curl;
pub use program::{Replacement, TARGET, replace_program};

use crate::home::Home;
use crate::release::{
    FileEntry, History, ImageStore, MANIFEST_NAME, Manifest, ReleaseError, Rollback,
    SIGNATURE_NAME, TrustedKeys, swap,
};

pub const RELEASES: &str = "https://github.com/PRAVEENCHOURASIA01/mayfly/releases";
const LARGEST_TEXT: u64 = 64 * 1024;

#[derive(Debug, Error)]
pub enum UpdateError {
    #[error(transparent)]
    Release(#[from] ReleaseError),
    #[error("curl was not found; install it with your package manager")]
    NoCurl,
    #[error("curl could not run: {0}")]
    CurlStart(io::Error),
    #[error("the download failed: {complaint}")]
    Curl {
        code: Option<i32>,
        complaint: String,
    },
    #[error("no published release was found at {0}")]
    NotPublished(String),
    #[error("{0} sent more data than the signed manifest allows")]
    TooLarge(String),
    #[error("{path} could not be used: {source}")]
    File { path: PathBuf, source: io::Error },
}

impl UpdateError {
    fn means_missing(&self) -> bool {
        matches!(self, UpdateError::Curl { code: Some(curl::REFUSED), complaint } if complaint.ends_with(curl::MISSING))
    }

    fn file(path: &Path, source: io::Error) -> Self {
        UpdateError::File {
            path: path.to_owned(),
            source,
        }
    }
}

#[derive(Debug)]
pub struct Updater<'a> {
    pub home: &'a Home,
    pub keys: &'a TrustedKeys,
    pub curl: Curl,
    pub releases: String,
    pub architecture: &'static str,
}

#[derive(Debug)]
pub struct Offer {
    pub manifest: Manifest,
    pub installed: bool,
}

impl Updater<'_> {
    pub fn look(&self) -> Result<Offer, UpdateError> {
        let incoming = self.home.incoming();
        fs::create_dir_all(&incoming).map_err(|source| UpdateError::file(&incoming, source))?;
        for name in [MANIFEST_NAME, SIGNATURE_NAME] {
            let path = incoming.join(name);
            remove_file(&path)?;
            let address = format!(
                "{}/latest/download/{}-{name}",
                self.releases, self.architecture
            );
            self.curl
                .fetch(&address, &path, LARGEST_TEXT, &mut |_| {})
                .map_err(|error| {
                    if error.means_missing() {
                        UpdateError::NotPublished(self.releases.clone())
                    } else {
                        error
                    }
                })?;
        }
        let manifest = self.store(&incoming).offered(
            self.keys,
            &History::at(self.home.history()),
            Rollback::Refuse,
        )?;
        let installed = self
            .store(&self.home.images())
            .signed_manifest(self.keys)
            .is_ok_and(|current| current.serial >= manifest.serial);
        Ok(Offer {
            manifest,
            installed,
        })
    }

    pub fn download_images(
        &self,
        manifest: &Manifest,
        progress: &mut dyn FnMut(&str, u64, u64),
    ) -> Result<(), UpdateError> {
        let incoming = self.home.incoming();
        let owned = self.reusable();
        for file in manifest.files() {
            let output = incoming.join(&file.name);
            if let Some(source) = owned.get(&file.sha256) {
                remove_file(&output)?;
                fs::hard_link(source, &output)
                    .or_else(|_| fs::copy(source, &output).map(drop))
                    .map_err(|source| UpdateError::file(&output, source))?;
            } else {
                self.download(manifest, file, &output, progress)?;
            }
        }
        self.remove_partial(&incoming)?;
        self.store(&incoming).check(
            self.keys,
            &History::at(self.home.history()),
            Rollback::Refuse,
        )?;
        Ok(())
    }

    pub fn download_program(
        &self,
        manifest: &Manifest,
        file: &FileEntry,
        progress: &mut dyn FnMut(&str, u64, u64),
    ) -> Result<PathBuf, UpdateError> {
        let output = self.home.incoming_program();
        self.download(manifest, file, &output, progress)?;
        Ok(output)
    }

    pub fn install_images(&self) -> Result<(), UpdateError> {
        swap::install(self.home).map_err(|source| UpdateError::file(&self.home.images(), source))
    }

    pub fn discard(&self) -> Result<(), UpdateError> {
        remove_folder(&self.home.incoming())
    }

    fn download(
        &self,
        manifest: &Manifest,
        file: &FileEntry,
        output: &Path,
        progress: &mut dyn FnMut(&str, u64, u64),
    ) -> Result<(), UpdateError> {
        if file.check(output).is_ok() {
            return Ok(());
        }
        let partial = self
            .home
            .incoming()
            .join(format!("{}.partial", &file.sha256[..16]));
        let address = format!(
            "{}/download/v{}/{}-{}",
            self.releases, manifest.version, self.architecture, file.name
        );
        if fs::metadata(&partial).map_or(0, |facts| facts.len()) != file.size {
            self.curl
                .fetch(&address, &partial, file.size, &mut |size| {
                    progress(&file.name, size, file.size);
                })?;
        }
        if let Err(error) = file.check(&partial) {
            remove_file(&partial)?;
            return Err(error.into());
        }
        fs::rename(&partial, output).map_err(|source| UpdateError::file(output, source))
    }

    fn reusable(&self) -> BTreeMap<String, PathBuf> {
        let images = self.home.images();
        let Ok(current) = self.store(&images).signed_manifest(self.keys) else {
            return BTreeMap::new();
        };
        current
            .files()
            .map(|file| (file, images.join(&file.name)))
            .filter(|(file, path)| file.check(path).is_ok())
            .map(|(file, path)| (file.sha256.clone(), path))
            .collect()
    }

    fn remove_partial(&self, incoming: &Path) -> Result<(), UpdateError> {
        let entries =
            fs::read_dir(incoming).map_err(|source| UpdateError::file(incoming, source))?;
        for entry in entries.map_while(Result::ok) {
            if entry.path().extension().is_some_and(|end| end == "partial") {
                remove_file(&entry.path())?;
            }
        }
        Ok(())
    }

    fn store(&self, folder: &Path) -> ImageStore {
        ImageStore::new(folder.to_owned(), self.architecture)
    }
}

fn remove_file(path: &Path) -> Result<(), UpdateError> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            Err(UpdateError::file(path, error))
        }
        _ => Ok(()),
    }
}

fn remove_folder(path: &Path) -> Result<(), UpdateError> {
    match fs::remove_dir_all(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            Err(UpdateError::file(path, error))
        }
        _ => Ok(()),
    }
}
