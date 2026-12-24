mod checks;
mod render;

use serde::Serialize;

use crate::host::Host;

pub use render::render;

pub const PROOF_LIMIT: &str = "No check can prove that a computer is free of malware or monitoring. \
     If your safety depends on it, use Tails from a USB drive on hardware you trust.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Pass,
    Warn,
    Fail,
}

#[derive(Debug, Serialize)]
pub struct Check {
    pub id: &'static str,
    pub title: &'static str,
    pub status: Status,
    pub detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remedy: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub version: &'static str,
    pub host: Host,
    pub ready: bool,
    pub checks: Vec<Check>,
    pub limit: &'static str,
}

impl Report {
    fn new(host: Host, checks: Vec<Check>) -> Self {
        Report {
            version: env!("CARGO_PKG_VERSION"),
            host,
            ready: checks.iter().all(|check| check.status != Status::Fail),
            checks,
            limit: PROOF_LIMIT,
        }
    }
}

pub fn examine() -> Report {
    let host = Host::CURRENT;
    Report::new(
        host,
        vec![
            checks::platform(host),
            checks::virtualization(host),
            checks::qemu(host),
            checks::memory(),
            checks::disk(),
            checks::swap(),
            checks::screen(),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(status: Status) -> Check {
        Check {
            id: "sample",
            title: "Sample",
            status,
            detail: "detail".to_owned(),
            remedy: None,
        }
    }

    #[test]
    fn warnings_do_not_block_a_session_but_failures_do() {
        let warned = Report::new(
            Host::CURRENT,
            vec![check(Status::Pass), check(Status::Warn)],
        );
        let failed = Report::new(
            Host::CURRENT,
            vec![check(Status::Pass), check(Status::Fail)],
        );
        assert!(warned.ready);
        assert!(!failed.ready);
    }

    #[test]
    fn json_report_always_states_what_cannot_be_proved() {
        let report = Report::new(Host::CURRENT, vec![check(Status::Pass)]);
        let json = serde_json::to_string(&report).unwrap();
        assert!(json.contains("No check can prove"));
        assert!(json.contains("Tails"));
        assert!(!json.contains("remedy"));
    }

    #[test]
    fn examining_this_host_reports_every_check_once() {
        let report = examine();
        let ids: Vec<_> = report.checks.iter().map(|check| check.id).collect();
        let expected = [
            "platform",
            "virtualization",
            "qemu",
            "memory",
            "disk",
            "swap",
            "screen",
        ];
        assert_eq!(ids, expected);
        assert!(report.checks.iter().all(|check| !check.detail.is_empty()));
    }
}
