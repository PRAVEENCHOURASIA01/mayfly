use serde::{Deserialize, Serialize};

#[cfg(target_os = "linux")]
const OVERHEAD: u64 = 1024 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "state")]
pub enum MemoryLock {
    Locked,
    NotLocked { reason: String },
}

#[cfg(target_os = "linux")]
pub fn allowed(memory: u64) -> Result<(), String> {
    use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};

    let needed = memory + OVERHEAD;
    let limit = getrlimit(Resource::Memlock);
    if limit.current.is_none_or(|current| current >= needed) {
        return Ok(());
    }
    if limit.maximum.is_none_or(|maximum| maximum >= needed) {
        return setrlimit(
            Resource::Memlock,
            Rlimit {
                current: limit.maximum,
                maximum: limit.maximum,
            },
        )
        .map_err(|error| format!("the locked-memory limit could not be raised: {error}"));
    }
    Err(format!(
        "this user may lock {} MB, and the session needs {} MB",
        limit.maximum.unwrap_or(0) / 1_000_000,
        needed / 1_000_000
    ))
}

#[cfg(target_os = "macos")]
pub fn allowed(_memory: u64) -> Result<(), String> {
    Err("QEMU cannot lock memory on macOS, which encrypts its swap".to_owned())
}

#[cfg(windows)]
pub fn allowed(_memory: u64) -> Result<(), String> {
    Err("QEMU cannot lock memory on Windows".to_owned())
}

#[cfg(target_os = "linux")]
pub fn confirm(process: u32, memory: u64) -> MemoryLock {
    let status = std::fs::read_to_string(format!("/proc/{process}/status")).unwrap_or_default();
    let locked = locked_bytes(&status);
    if locked >= memory {
        MemoryLock::Locked
    } else {
        MemoryLock::NotLocked {
            reason: format!(
                "Linux reports {} MB locked of {} MB",
                locked / 1_000_000,
                memory / 1_000_000
            ),
        }
    }
}

#[cfg(target_os = "linux")]
fn locked_bytes(status: &str) -> u64 {
    status
        .lines()
        .find_map(|line| line.strip_prefix("VmLck:"))
        .and_then(|rest| rest.trim().strip_suffix(" kB"))
        .and_then(|number| number.parse::<u64>().ok())
        .map_or(0, |kib| kib * 1024)
}

#[cfg(not(target_os = "linux"))]
pub fn confirm(_process: u32, _memory: u64) -> MemoryLock {
    MemoryLock::NotLocked {
        reason: "this system offers no way to confirm a lock".to_owned(),
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn the_kernel_figure_is_read_in_bytes() {
        assert_eq!(
            locked_bytes("VmPin:\t 0 kB\nVmLck:\t  2048 kB\n"),
            2_097_152
        );
        assert_eq!(locked_bytes("nothing"), 0);
    }
}
