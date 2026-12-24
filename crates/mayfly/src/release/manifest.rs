use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use super::ReleaseError;

const FORMAT: u32 = 1;
const ROOT_HASH: &str = "roothash=";
const LONGEST_COMMAND_LINE: usize = 1500;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(transparent)]
pub struct SerialNumber(pub u64);

impl fmt::Display for SerialNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub format: u32,
    pub serial: SerialNumber,
    pub version: String,
    pub architecture: String,
    pub tor_browser: String,
    pub machines: Machines,
    pub programs: BTreeMap<String, FileEntry>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Machines {
    pub gateway: MachineFiles,
    pub desktop: MachineFiles,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MachineFiles {
    pub kernel: FileEntry,
    pub initrd: FileEntry,
    pub image: FileEntry,
    pub command_line: String,
}

impl MachineFiles {
    pub fn files(&self) -> [&FileEntry; 3] {
        [&self.kernel, &self.initrd, &self.image]
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FileEntry {
    pub name: String,
    pub size: u64,
    pub sha256: String,
}

impl Manifest {
    pub fn parse(bytes: &[u8]) -> Result<Self, ReleaseError> {
        let manifest: Manifest = serde_json::from_slice(bytes)
            .map_err(|error| ReleaseError::MalformedManifest(error.to_string()))?;
        manifest
            .validate()
            .map_err(ReleaseError::MalformedManifest)?;
        Ok(manifest)
    }

    pub fn files(&self) -> impl Iterator<Item = &FileEntry> {
        [&self.machines.gateway, &self.machines.desktop]
            .into_iter()
            .flat_map(MachineFiles::files)
    }

    fn validate(&self) -> Result<(), String> {
        if self.format != FORMAT {
            return Err(format!("format {} is not supported", self.format));
        }
        for text in [&self.version, &self.architecture, &self.tor_browser] {
            if text.is_empty() || !text.chars().all(is_name_character) {
                return Err(format!("{text:?} is not a valid name"));
            }
        }
        for target in self.programs.keys() {
            if target.is_empty() || !target.chars().all(is_name_character) {
                return Err(format!("{target:?} is not a valid platform name"));
            }
        }
        let mut names = Vec::new();
        for file in self.files().chain(self.programs.values()) {
            file.validate()?;
            if names.contains(&&file.name) {
                return Err(format!("{} is listed twice", file.name));
            }
            names.push(&file.name);
        }
        for machine in [&self.machines.gateway, &self.machines.desktop] {
            validate_command_line(&machine.command_line)?;
        }
        Ok(())
    }
}

impl FileEntry {
    fn validate(&self) -> Result<(), String> {
        let plain = !self.name.is_empty()
            && self.name.chars().all(is_name_character)
            && !self.name.starts_with('.');
        if !plain {
            return Err(format!("{:?} is not a plain file name", self.name));
        }
        if !is_hash(&self.sha256) {
            return Err(format!("{} has no valid SHA-256 hash", self.name));
        }
        Ok(())
    }
}

fn validate_command_line(line: &str) -> Result<(), String> {
    let printable = line.chars().all(|c| c == ' ' || c.is_ascii_graphic());
    if !printable || line.len() > LONGEST_COMMAND_LINE {
        return Err("a kernel command line is not plain text".to_owned());
    }
    let hashes: Vec<&str> = line
        .split(' ')
        .filter_map(|word| word.strip_prefix(ROOT_HASH))
        .collect();
    match hashes.as_slice() {
        [hash] if is_hash(hash) => Ok(()),
        _ => Err("a kernel command line does not name one root hash".to_owned()),
    }
}

fn is_name_character(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')
}

fn is_hash(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}
