mod arguments;
mod features;
mod lifetime;

use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};

use super::{Console, Hypervisor, Machine, MachineSpec, Role, VmError};
use crate::host::accelerator::Accelerator;
use crate::host::{Arch, Host, dumps};

pub use features::Features;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Execution {
    Accelerated(Accelerator),
    Emulated,
}

#[derive(Clone, Debug)]
pub struct QemuBackend {
    pub binary: PathBuf,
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
        let stdout = match spec.console {
            Console::Off => Stdio::null(),
            Console::Captured => Stdio::piped(),
        };
        let mut command = Command::new(&self.binary);
        command
            .args(arguments)
            .stdin(Stdio::null())
            .stdout(stdout)
            .stderr(Stdio::inherit());
        if !self.features.exit_with_parent {
            lifetime::tie(&mut command).map_err(|source| VmError::Start { role, source })?;
        }
        let child = command
            .spawn()
            .map_err(|source| VmError::Start { role, source })?;
        Ok(Box::new(QemuMachine { role, child }))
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

    fn is_running(&mut self) -> Result<bool, VmError> {
        self.child
            .try_wait()
            .map(|status| status.is_none())
            .map_err(|source| VmError::Stop {
                role: self.role,
                source,
            })
    }

    fn take_console(&mut self) -> Option<ChildStdout> {
        self.child.stdout.take()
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
            eprintln!("mayfly: {error}");
        }
    }
}
