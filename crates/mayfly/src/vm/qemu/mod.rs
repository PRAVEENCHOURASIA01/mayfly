mod arguments;
mod features;
mod lifetime;
pub mod locking;

use std::fmt;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, ChildStderr, Command, Stdio};

use super::{Hypervisor, Machine, MachineSpec, Role, VmError};
use crate::host::accelerator::Accelerator;
use crate::host::{Arch, Host, System, dumps};
use crate::trouble;

pub use features::Features;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Execution {
    Accelerated(Accelerator),
    Emulated,
}

impl fmt::Display for Execution {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Execution::Accelerated(accelerator) => accelerator.fmt(f),
            Execution::Emulated => f.write_str("emulated"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct QemuBackend {
    pub binary: PathBuf,
    pub system: System,
    pub arch: Arch,
    pub execution: Execution,
    pub features: Features,
}

impl QemuBackend {
    pub fn new(binary: PathBuf, host: Host, execution: Execution) -> std::io::Result<Self> {
        dumps::forbid()?;
        let features = Features::probe(&binary)?;
        Ok(QemuBackend {
            binary,
            system: host.system,
            arch: host.arch,
            execution,
            features,
        })
    }
}

impl Hypervisor for QemuBackend {
    fn start(&self, spec: &MachineSpec) -> Result<Box<dyn Machine>, VmError> {
        let role = spec.network.role();
        let arguments = arguments::build(self, spec)?;
        let stdin = match spec.bridges {
            Some(_) => Stdio::piped(),
            None => Stdio::null(),
        };
        let mut command = Command::new(&self.binary);
        command
            .args(arguments)
            .stdin(stdin)
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        lifetime::separate(&mut command);
        if !self.features.exit_with_parent {
            lifetime::tie(&mut command).map_err(|source| VmError::Start { role, source })?;
        }
        let child = command
            .spawn()
            .map_err(|source| VmError::Start { role, source })?;
        let mut machine = QemuMachine { role, child };
        if let (Some(bridges), Some(mut input)) = (&spec.bridges, machine.child.stdin.take()) {
            input
                .write_all(bridges.as_bytes())
                .map_err(|source| VmError::Start { role, source })?;
        }
        Ok(Box::new(machine))
    }
}

#[derive(Debug)]
struct QemuMachine {
    role: Role,
    child: Child,
}

impl Machine for QemuMachine {
    fn role(&self) -> Role {
        self.role
    }

    fn process_id(&self) -> u32 {
        self.child.id()
    }

    fn messages(&mut self) -> Option<ChildStderr> {
        self.child.stderr.take()
    }

    fn is_running(&mut self) -> Result<bool, VmError> {
        self.child
            .try_wait()
            .map(|status| status.is_none())
            .map_err(|source| VmError::Stop {
                role: self.role,
                source,
            })
    }

    fn kill(&mut self) -> Result<(), VmError> {
        let role = self.role;
        let failed = |source| VmError::Stop { role, source };
        if self.child.try_wait().map_err(failed)?.is_none() {
            self.child.kill().map_err(failed)?;
            self.child.wait().map_err(failed)?;
        }
        Ok(())
    }
}

impl Drop for QemuMachine {
    fn drop(&mut self) {
        if let Err(error) = self.kill() {
            trouble::report(error);
        }
    }
}
