pub mod bridge;
pub mod burn;
pub mod doctor;
pub mod export;
pub mod leaktest;
pub mod newid;
mod signals;
pub mod status;
pub mod uninstall;
pub mod up;
pub mod update;
pub mod verify;

use std::io::{self, Write};

use serde::Serialize;
use thiserror::Error;

use crate::exit::Exit;
use crate::home::HomeError;
use crate::release::{ReleaseError, TrustedKeys};
use crate::session::SessionError;
use crate::session::claim::ClaimError;
use crate::session::remote::RemoteError;

pub type Outcome = Result<Exit, CommandError>;

#[derive(Debug, Error)]
#[error("{message}")]
pub struct CommandError {
    pub message: String,
    pub exit: Exit,
}

impl CommandError {
    pub fn new(exit: Exit, message: impl Into<String>) -> Self {
        CommandError {
            message: message.into(),
            exit,
        }
    }
}

impl From<io::Error> for CommandError {
    fn from(error: io::Error) -> Self {
        CommandError::new(Exit::Failure, error.to_string())
    }
}

impl From<HomeError> for CommandError {
    fn from(error: HomeError) -> Self {
        CommandError::new(Exit::Failure, error.to_string())
    }
}

impl From<ReleaseError> for CommandError {
    fn from(error: ReleaseError) -> Self {
        CommandError::new(Exit::NotVerified, error.to_string())
    }
}

impl From<ClaimError> for CommandError {
    fn from(error: ClaimError) -> Self {
        let exit = match error {
            ClaimError::Busy => Exit::AlreadyRunning,
            _ => Exit::Failure,
        };
        CommandError::new(exit, error.to_string())
    }
}

impl From<SessionError> for CommandError {
    fn from(error: SessionError) -> Self {
        match error {
            SessionError::Claim(error) => error.into(),
            SessionError::Release(error) => error.into(),
            other => CommandError::new(Exit::Failure, other.to_string()),
        }
    }
}

impl From<RemoteError> for CommandError {
    fn from(error: RemoteError) -> Self {
        let exit = match error {
            RemoteError::NoSession => Exit::NoSession,
            _ => Exit::Failure,
        };
        CommandError::new(exit, error.to_string())
    }
}

fn print_json(value: &impl Serialize) -> io::Result<()> {
    let mut out = io::stdout().lock();
    serde_json::to_writer_pretty(&mut out, value)?;
    writeln!(out)
}

#[cfg(feature = "diagnostics")]
fn trusted_keys() -> Result<TrustedKeys, CommandError> {
    match std::env::var_os("MAYFLY_TEST_KEYS") {
        Some(path) => Ok(TrustedKeys::parse(&std::fs::read_to_string(path)?)?),
        None => Ok(TrustedKeys::embedded()?),
    }
}

#[cfg(not(feature = "diagnostics"))]
fn trusted_keys() -> Result<TrustedKeys, CommandError> {
    Ok(TrustedKeys::embedded()?)
}

fn confirm(question: &str) -> io::Result<bool> {
    let mut err = io::stderr().lock();
    write!(err, "{question} [y/N] ")?;
    err.flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    Ok(matches!(
        answer.trim().to_ascii_lowercase().as_str(),
        "y" | "yes"
    ))
}

fn size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut amount = bytes as f64;
    let mut unit = 0;
    while amount >= 999.5 && unit < UNITS.len() - 1 {
        amount /= 1000.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{amount:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_short_and_true() {
        assert_eq!(size(0), "0 B");
        assert_eq!(size(999), "999 B");
        assert_eq!(size(1_500), "1.5 KB");
        assert_eq!(size(2_000_000_000), "2.0 GB");
    }
}
