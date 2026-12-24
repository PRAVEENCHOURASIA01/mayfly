use std::io;
use std::path::PathBuf;

use thiserror::Error;

use super::SerialNumber;

#[derive(Debug, Error)]
pub enum ReleaseError {
    #[error("this build of mayfly trusts no release key, so it cannot check any image")]
    NoTrustedKey,
    #[error("a trusted key in this build is unreadable: {0}")]
    TrustedKey(ssh_key::Error),
    #[error("no images are installed in {0}")]
    Missing(PathBuf),
    #[error("{path} could not be read: {source}")]
    Read { path: PathBuf, source: io::Error },
    #[error("{path} could not be written: {source}")]
    Write { path: PathBuf, source: io::Error },
    #[error("{0} is too large to be genuine")]
    TooLarge(PathBuf),
    #[error("the manifest signature is not a valid signature file")]
    MalformedSignature,
    #[error("the manifest was not signed by a key this build trusts")]
    Untrusted,
    #[error("the signed manifest is malformed: {0}")]
    MalformedManifest(String),
    #[error("these images are for {found}, but this computer needs {wanted}")]
    WrongArchitecture { found: String, wanted: String },
    #[error(
        "release {offered} is older than release {newest}, which this computer has already accepted"
    )]
    Older {
        offered: SerialNumber,
        newest: SerialNumber,
    },
    #[error("{name} has {found} bytes, but the signed manifest says {wanted}")]
    WrongSize {
        name: String,
        found: u64,
        wanted: u64,
    },
    #[error("{name} does not match the hash in the signed manifest")]
    Damaged { name: String },
    #[error("the check of {0} stopped unexpectedly")]
    Interrupted(String),
}
