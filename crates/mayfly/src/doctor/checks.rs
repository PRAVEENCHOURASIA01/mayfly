use sysinfo::{MemoryRefreshKind, RefreshKind, System as Machine};

use super::{Check, Status};
use crate::host::{Host, accelerator, qemu};

const GIB: u64 = 1024 * 1024 * 1024;
const MIB: u64 = 1024 * 1024;
const GATEWAY_MEMORY: u64 = 512 * MIB;
const LITE_DESKTOP_MEMORY: u64 = 2 * GIB;
const FULL_DESKTOP_MEMORY: u64 = 4 * GIB;

pub fn platform(host: Host) -> Check {
    Check {
        id: "platform",
        title: "Platform",
        status: Status::Warn,
        detail: format!(
            "{} is experimental: it has not passed the full test suite on real hardware",
            host.label()
        ),
        remedy: None,
    }
}

pub fn virtualization(host: Host) -> Check {
    let (status, detail, remedy) = match accelerator::detect(host.system) {
        Ok(found) => (Status::Pass, format!("{found} is available"), None),
        Err(missing) => (
            Status::Fail,
            missing.reason,
            Some(missing.remedy.to_owned()),
        ),
    };
    Check {
        id: "virtualization",
        title: "Hardware virtualization",
        status,
        detail,
        remedy,
    }
}

pub fn qemu(host: Host) -> Check {
    let (status, detail, remedy) = match qemu::locate(host) {
        Ok(found) => (
            Status::Pass,
            format!("version {} at {}", found.version, found.path.display()),
            None,
        ),
        Err(error) => (
            Status::Fail,
            error.to_string(),
            Some(format!(
                "Install QEMU {} or newer with your package manager.",
                qemu::MINIMUM
            )),
        ),
    };
    Check {
        id: "qemu",
        title: "QEMU",
        status,
        detail,
        remedy,
    }
}

pub fn memory() -> Check {
    let machine = Machine::new_with_specifics(
        RefreshKind::nothing().with_memory(MemoryRefreshKind::nothing().with_ram()),
    );
    match machine {
        Ok(machine) => judge_memory(machine.available_memory(), machine.total_memory()),
        Err(error) => Check {
            id: "memory",
            title: "Memory",
            status: Status::Fail,
            detail: format!("available memory could not be read: {error}"),
            remedy: None,
        },
    }
}

fn judge_memory(available: u64, total: u64) -> Check {
    let free = format!(
        "{:.1} GB available of {:.1} GB",
        gigabytes(available),
        gigabytes(total)
    );
    let (status, detail, remedy) = if available >= GATEWAY_MEMORY + FULL_DESKTOP_MEMORY {
        (
            Status::Pass,
            format!("{free}, enough for a full session"),
            None,
        )
    } else if available >= GATEWAY_MEMORY + LITE_DESKTOP_MEMORY {
        (
            Status::Warn,
            format!("{free}, enough for a lite session only"),
            Some("Close other programs to run a full session.".to_owned()),
        )
    } else {
        (
            Status::Fail,
            format!("{free}, too little for any session"),
            Some("Close other programs. A lite session needs 2.5 GB.".to_owned()),
        )
    };
    Check {
        id: "memory",
        title: "Memory",
        status,
        detail,
        remedy,
    }
}

fn gigabytes(bytes: u64) -> f64 {
    bytes as f64 / GIB as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_is_judged_against_both_profiles() {
        assert_eq!(judge_memory(8 * GIB, 16 * GIB).status, Status::Pass);
        assert_eq!(judge_memory(3 * GIB, 16 * GIB).status, Status::Warn);
        assert_eq!(judge_memory(2 * GIB, 16 * GIB).status, Status::Fail);
    }

    #[test]
    fn memory_limits_are_inclusive() {
        let full = GATEWAY_MEMORY + FULL_DESKTOP_MEMORY;
        let lite = GATEWAY_MEMORY + LITE_DESKTOP_MEMORY;
        assert_eq!(judge_memory(full, 16 * GIB).status, Status::Pass);
        assert_eq!(judge_memory(full - 1, 16 * GIB).status, Status::Warn);
        assert_eq!(judge_memory(lite, 16 * GIB).status, Status::Warn);
        assert_eq!(judge_memory(lite - 1, 16 * GIB).status, Status::Fail);
    }
}
