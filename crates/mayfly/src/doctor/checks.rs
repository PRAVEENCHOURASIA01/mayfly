use super::{Check, Status};
use crate::host::memory as host_memory;
use crate::host::privacy::{self, Finding};
use crate::host::{Host, accelerator, qemu};
use crate::session::size::{Profile, needed};

const GIB: u64 = 1024 * 1024 * 1024;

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
    match host_memory::read() {
        Ok(memory) => judge_memory(memory.available, memory.total),
        Err(error) => Check {
            id: "memory",
            title: "Memory",
            status: Status::Fail,
            detail: error,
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
    let (status, detail, remedy) = if available >= needed(Profile::Full) {
        (
            Status::Pass,
            format!("{free}, enough for a full session"),
            None,
        )
    } else if available >= needed(Profile::Lite) {
        (
            Status::Warn,
            format!("{free}, enough for a lite session only"),
            Some("Close other programs to run a full session.".to_owned()),
        )
    } else {
        (
            Status::Fail,
            format!("{free}, too little for any session"),
            Some("Close other programs. A lite session needs 3 GB.".to_owned()),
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

pub fn disk() -> Check {
    advise(
        "disk",
        "Disk encryption",
        privacy::disk(),
        "Turn on full disk encryption. Session memory can reach this disk through swap or sleep.",
    )
}

pub fn swap() -> Check {
    advise(
        "swap",
        "Swap",
        privacy::swap(),
        "Encrypt swap or turn it off. Session memory can be written there.",
    )
}

pub fn screen() -> Check {
    advise(
        "screen",
        "Screen capture",
        privacy::screen_watchers(),
        "Quit these programs. They can see everything in a session window.",
    )
}

fn advise(id: &'static str, title: &'static str, finding: Finding, remedy: &str) -> Check {
    let (status, detail, remedy) = match finding {
        Finding::Safe(detail) => (Status::Pass, detail, None),
        Finding::AtRisk(detail) => (Status::Warn, detail, Some(remedy.to_owned())),
        Finding::Unknown(detail) => (Status::Warn, detail, None),
    };
    Check {
        id,
        title,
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
        assert_eq!(judge_memory(4 * GIB, 16 * GIB).status, Status::Warn);
        assert_eq!(judge_memory(2 * GIB, 16 * GIB).status, Status::Fail);
    }

    #[test]
    fn memory_limits_are_inclusive() {
        let full = needed(Profile::Full);
        let lite = needed(Profile::Lite);
        assert_eq!(judge_memory(full, 16 * GIB).status, Status::Pass);
        assert_eq!(judge_memory(full - 1, 16 * GIB).status, Status::Warn);
        assert_eq!(judge_memory(lite, 16 * GIB).status, Status::Warn);
        assert_eq!(judge_memory(lite - 1, 16 * GIB).status, Status::Fail);
    }
}
