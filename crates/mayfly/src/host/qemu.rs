use std::env;
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Serialize;
use thiserror::Error;

use super::{Arch, Host, System};

pub const MINIMUM: Version = Version { major: 8, minor: 0 };

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

#[derive(Clone, Debug)]
pub struct Qemu {
    pub path: PathBuf,
    pub version: Version,
}

#[derive(Debug, Error)]
pub enum QemuError {
    #[error("{0} was not found")]
    Missing(&'static str),
    #[error("{path} could not be started: {source}")]
    Unusable {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{path} did not report a version")]
    UnknownVersion { path: PathBuf },
    #[error("QEMU {found} is too old; Mayfly needs {MINIMUM} or newer")]
    TooOld { found: Version },
}

pub fn binary_name(arch: Arch) -> &'static str {
    match arch {
        Arch::Arm64 => "qemu-system-aarch64",
        Arch::X86_64 => "qemu-system-x86_64",
    }
}

fn well_known_directories(system: System) -> &'static [&'static str] {
    match system {
        System::Macos => &["/opt/homebrew/bin", "/usr/local/bin"],
        System::Linux => &["/usr/bin", "/usr/local/bin"],
        System::Windows => &[r"C:\Program Files\qemu", r"C:\msys64\ucrt64\bin"],
    }
}

fn find(host: Host) -> Option<PathBuf> {
    let file = format!("{}{}", binary_name(host.arch), env::consts::EXE_SUFFIX);
    let search_path = env::var_os("PATH").unwrap_or_default();
    env::split_paths(&search_path)
        .filter(|directory| directory.is_absolute())
        .chain(
            well_known_directories(host.system)
                .iter()
                .map(PathBuf::from),
        )
        .map(|directory| directory.join(&file))
        .find(|candidate| candidate.is_file())
}

pub fn locate(host: Host) -> Result<Qemu, QemuError> {
    let path = find(host).ok_or(QemuError::Missing(binary_name(host.arch)))?;
    let version = read_version(&path)?;
    if version < MINIMUM {
        return Err(QemuError::TooOld { found: version });
    }
    Ok(Qemu { path, version })
}

fn read_version(path: &Path) -> Result<Version, QemuError> {
    let output = Command::new(path)
        .arg("--version")
        .stdin(Stdio::null())
        .output()
        .map_err(|source| QemuError::Unusable {
            path: path.to_owned(),
            source,
        })?;
    parse_version(&String::from_utf8_lossy(&output.stdout)).ok_or_else(|| {
        QemuError::UnknownVersion {
            path: path.to_owned(),
        }
    })
}

fn parse_version(text: &str) -> Option<Version> {
    let number = text
        .lines()
        .next()?
        .strip_prefix("QEMU emulator version ")?
        .split_whitespace()
        .next()?;
    let mut parts = number.split('.');
    Some(Version {
        major: parts.next()?.parse().ok()?,
        minor: parts.next()?.parse().ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_plain_and_distribution_versions() {
        let plain = "QEMU emulator version 11.2.0\nCopyright (c) 2003-2026";
        let debian = "QEMU emulator version 10.0.7 (Debian 1:10.0.7+ds-0+deb13u1)\n";
        assert_eq!(
            parse_version(plain),
            Some(Version {
                major: 11,
                minor: 2
            })
        );
        assert_eq!(
            parse_version(debian),
            Some(Version {
                major: 10,
                minor: 0
            })
        );
    }

    #[test]
    fn rejects_text_that_is_not_a_version() {
        assert_eq!(parse_version(""), None);
        assert_eq!(parse_version("QEMU emulator version x.y"), None);
        assert_eq!(parse_version("something else 11.2.0"), None);
    }

    #[test]
    fn versions_compare_by_number() {
        let nine = Version { major: 9, minor: 9 };
        let ten = Version {
            major: 10,
            minor: 0,
        };
        assert!(nine < ten);
        assert!(MINIMUM < nine);
    }
}
