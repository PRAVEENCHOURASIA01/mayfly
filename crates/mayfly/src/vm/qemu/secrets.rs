use std::io;
use std::path::PathBuf;
use std::process::Stdio;

use crate::vm::MachineSpec;

#[cfg(unix)]
pub fn source(_spec: &MachineSpec) -> PathBuf {
    PathBuf::from("/dev/stdin")
}

#[cfg(unix)]
pub fn prepare(spec: &MachineSpec) -> io::Result<Stdio> {
    Ok(match spec.bridges {
        Some(_) => Stdio::piped(),
        None => Stdio::null(),
    })
}

#[cfg(windows)]
pub fn source(spec: &MachineSpec) -> PathBuf {
    spec.channel
        .as_deref()
        .map_or_else(PathBuf::new, |channel| channel.with_file_name("bridges"))
}

#[cfg(windows)]
pub fn prepare(spec: &MachineSpec) -> io::Result<Stdio> {
    if let Some(bridges) = &spec.bridges {
        std::fs::write(source(spec), bridges)?;
    }
    Ok(Stdio::null())
}
