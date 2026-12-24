pub mod accelerator;
pub mod dumps;
pub mod memory;
pub mod privacy;
pub mod qemu;

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum System {
    Macos,
    Linux,
    Windows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Arch {
    Arm64,
    #[serde(rename = "x86_64")]
    X86_64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Host {
    pub system: System,
    pub arch: Arch,
}

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
compile_error!("Mayfly supports macOS, Linux and Windows hosts");

#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
compile_error!("Mayfly supports arm64 and x86_64 hosts");

impl Host {
    pub const CURRENT: Host = Host {
        system: if cfg!(target_os = "macos") {
            System::Macos
        } else if cfg!(target_os = "windows") {
            System::Windows
        } else {
            System::Linux
        },
        arch: if cfg!(target_arch = "aarch64") {
            Arch::Arm64
        } else {
            Arch::X86_64
        },
    };

    pub fn label(self) -> &'static str {
        match (self.system, self.arch) {
            (System::Macos, Arch::Arm64) => "macOS arm64",
            (System::Macos, Arch::X86_64) => "macOS x86_64",
            (System::Linux, Arch::Arm64) => "Linux arm64",
            (System::Linux, Arch::X86_64) => "Linux x86_64",
            (System::Windows, Arch::Arm64) => "Windows arm64",
            (System::Windows, Arch::X86_64) => "Windows x86_64",
        }
    }
}
