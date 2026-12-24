use std::fmt;

use serde::Serialize;

use super::System;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Accelerator {
    Hvf,
    Kvm,
    Whpx,
}

impl fmt::Display for Accelerator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Accelerator::Hvf => "HVF",
            Accelerator::Kvm => "KVM",
            Accelerator::Whpx => "WHPX",
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unavailable {
    pub reason: String,
    pub remedy: &'static str,
}

impl Accelerator {
    pub fn native_to(system: System) -> Self {
        match system {
            System::Macos => Accelerator::Hvf,
            System::Linux => Accelerator::Kvm,
            System::Windows => Accelerator::Whpx,
        }
    }
}

pub fn detect(system: System) -> Result<Accelerator, Unavailable> {
    platform::check_available().map(|()| Accelerator::native_to(system))
}

#[cfg(target_os = "macos")]
mod platform {
    use std::process::{Command, Stdio};

    use super::Unavailable;

    pub fn check_available() -> Result<(), Unavailable> {
        let output = Command::new("/usr/sbin/sysctl")
            .args(["-n", "kern.hv_support"])
            .stdin(Stdio::null())
            .output()
            .map_err(|error| Unavailable {
                reason: format!("sysctl could not be started: {error}"),
                remedy: "Run `sysctl kern.hv_support` in a terminal and check that it prints 1.",
            })?;
        if output.stdout.trim_ascii() == b"1" {
            Ok(())
        } else {
            Err(Unavailable {
                reason: "macOS reports that the Hypervisor framework is not available".to_owned(),
                remedy: "Mayfly needs a physical Mac, or a virtual machine that allows nested virtualization.",
            })
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use std::fs::OpenOptions;
    use std::io::ErrorKind;

    use super::Unavailable;

    pub fn check_available() -> Result<(), Unavailable> {
        match OpenOptions::new().read(true).write(true).open("/dev/kvm") {
            Ok(_) => Ok(()),
            Err(error) => Err(explain(error.kind(), &error.to_string())),
        }
    }

    fn explain(kind: ErrorKind, message: &str) -> Unavailable {
        Unavailable {
            reason: format!("/dev/kvm could not be opened: {message}"),
            remedy: match kind {
                ErrorKind::PermissionDenied => {
                    "Add your user to the kvm group with `sudo usermod -aG kvm \"$USER\"`, then log out and back in."
                }
                _ => {
                    "Turn on virtualization (Intel VT-x or AMD-V) in the firmware settings, then load the kvm_intel or kvm_amd module."
                }
            },
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn permission_and_absence_get_different_advice() {
            let denied = explain(ErrorKind::PermissionDenied, "denied");
            let absent = explain(ErrorKind::NotFound, "absent");
            assert!(denied.remedy.contains("kvm group"));
            assert!(absent.remedy.contains("firmware"));
        }
    }
}

#[cfg(windows)]
mod platform {
    use std::ffi::c_void;
    use std::mem::transmute;
    use std::ptr;

    use windows_sys::Win32::System::LibraryLoader::{
        GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
    };
    use windows_sys::core::{s, w};

    use super::Unavailable;

    const CAPABILITY_HYPERVISOR_PRESENT: i32 = 0;
    const REMEDY: &str =
        "Turn on \"Windows Hypervisor Platform\" in Windows Features, then restart.";

    type GetCapability = unsafe extern "system" fn(i32, *mut c_void, u32, *mut u32) -> i32;

    pub fn check_available() -> Result<(), Unavailable> {
        match hypervisor_present() {
            Ok(true) => Ok(()),
            Ok(false) => Err(Unavailable {
                reason: "Windows reports that no hypervisor is running".to_owned(),
                remedy: REMEDY,
            }),
            Err(reason) => Err(Unavailable {
                reason: reason.to_owned(),
                remedy: REMEDY,
            }),
        }
    }

    fn hypervisor_present() -> Result<bool, &'static str> {
        let library = unsafe {
            LoadLibraryExW(
                w!("WinHvPlatform.dll"),
                ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
        };
        if library.is_null() {
            return Err("WinHvPlatform.dll is not installed");
        }
        let symbol = unsafe { GetProcAddress(library, s!("WHvGetCapability")) }
            .ok_or("WinHvPlatform.dll has no WHvGetCapability function")?;
        let get_capability: GetCapability = unsafe { transmute(symbol) };
        let mut present: i32 = 0;
        let mut written: u32 = 0;
        let result = unsafe {
            get_capability(
                CAPABILITY_HYPERVISOR_PRESENT,
                ptr::from_mut(&mut present).cast(),
                size_of::<i32>() as u32,
                &mut written,
            )
        };
        if result < 0 {
            return Err("the Windows Hypervisor Platform refused to report its state");
        }
        Ok(present != 0)
    }
}
