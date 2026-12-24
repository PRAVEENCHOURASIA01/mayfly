pub mod qemu;

use std::fmt;
use std::io;
use std::path::PathBuf;

use thiserror::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Gateway,
    Desktop,
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Role::Gateway => "gateway",
            Role::Desktop => "desktop",
        })
    }
}

#[derive(Clone, Debug)]
pub enum Network {
    Gateway { link: PathBuf },
    Desktop { link: PathBuf },
}

impl Network {
    pub fn role(&self) -> Role {
        match self {
            Network::Gateway { .. } => Role::Gateway,
            Network::Desktop { .. } => Role::Desktop,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    Native,
    #[cfg(feature = "diagnostics")]
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Screen {
    pub width: u32,
    pub height: u32,
    pub window: Window,
}

#[cfg(feature = "diagnostics")]
#[derive(Clone, Debug, Default)]
pub struct Diagnostics {
    pub console: Option<PathBuf>,
    pub control: Option<PathBuf>,
    pub uplink_capture: Option<PathBuf>,
}

#[derive(Clone, Debug)]
pub struct MachineSpec {
    pub network: Network,
    pub memory_mib: u32,
    pub cpus: u32,
    pub kernel: PathBuf,
    pub initrd: PathBuf,
    pub command_line: String,
    pub root_image: Option<PathBuf>,
    pub bridges: Option<String>,
    pub screen: Option<Screen>,
    #[cfg(feature = "diagnostics")]
    pub diagnostics: Diagnostics,
}

#[derive(Debug, Error)]
pub enum VmError {
    #[error("the {role} machine could not be started: {source}")]
    Start { role: Role, source: io::Error },
    #[error("the {role} machine could not be stopped: {source}")]
    Stop { role: Role, source: io::Error },
    #[error("the path {0} contains a character that QEMU options cannot carry")]
    UnsupportedPath(PathBuf),
}

pub trait Hypervisor {
    fn start(&self, spec: &MachineSpec) -> Result<Box<dyn Machine>, VmError>;
}

pub trait Machine: fmt::Debug + Send {
    fn role(&self) -> Role;
    fn process_id(&self) -> u32;
    fn is_running(&mut self) -> Result<bool, VmError>;
    fn kill(&mut self) -> Result<(), VmError>;
}
