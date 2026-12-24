use std::io;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use mayfly_channel::Probe;

use super::decoy::Decoy;
use super::state::{Finding, Isolation, ProbeReport, Reply};

const LIMIT: Duration = Duration::from_secs(20);
const MOST_FINDINGS: usize = 100;
const FEWEST_FINDINGS: usize = 20;

#[derive(Debug)]
pub struct ProbeRun {
    pub decoy: Decoy,
    started: Instant,
    findings: Vec<Finding>,
    pub replies: Vec<Sender<Isolation>>,
}

impl ProbeRun {
    pub fn start(replies: Vec<Sender<Isolation>>) -> io::Result<Self> {
        Ok(ProbeRun {
            decoy: Decoy::open()?,
            started: Instant::now(),
            findings: Vec::new(),
            replies,
        })
    }

    pub fn add(&mut self, probe: &Probe) {
        if self.findings.len() < MOST_FINDINGS {
            self.findings.push(Finding {
                name: probe.name.to_string(),
                reply: probe.reply.into(),
                control: probe.control,
            });
        }
    }

    pub fn is_late(&self) -> bool {
        self.started.elapsed() > LIMIT
    }

    pub fn finish(mut self, announced: Option<u16>) -> Isolation {
        self.findings
            .sort_by(|a, b| (b.control, &a.name).cmp(&(a.control, &b.name)));
        let report = ProbeReport {
            findings: std::mem::take(&mut self.findings),
            connections_to_this_computer: self.decoy.reached(),
            took_ms: u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX),
        };
        let verdict = judge(report, announced);
        for reply in self.replies.drain(..) {
            reply.send(verdict.clone()).ok();
        }
        verdict
    }
}

fn judge(report: ProbeReport, announced: Option<u16>) -> Isolation {
    let leaked = report
        .findings
        .iter()
        .any(|finding| finding.reply == Reply::Answered && !finding.control);
    if leaked || report.connections_to_this_computer > 0 {
        return Isolation::Failed(report);
    }
    let count = report.findings.len();
    let controls = report.findings.iter().filter(|finding| finding.control);
    let silent = controls
        .clone()
        .filter(|finding| finding.reply != Reply::Answered)
        .count();
    let unsent = report
        .findings
        .iter()
        .filter(|finding| finding.reply == Reply::NotSent)
        .count();
    let reason = match announced {
        None => Some("the desktop did not finish the probes in time".to_owned()),
        Some(announced) if usize::from(announced) != count || count < FEWEST_FINDINGS => {
            Some(format!("{count} of {announced} probes were reported"))
        }
        Some(_) if controls.count() == 0 || silent > 0 => Some(format!(
            "{silent} control probes got no answer, so the other results prove nothing"
        )),
        Some(_) if unsent > 0 => Some(format!("{unsent} probes could not be sent")),
        Some(_) => None,
    };
    match reason {
        Some(reason) => Isolation::Inconclusive { reason, report },
        None => Isolation::Passed(report),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(closed: usize, controls: usize) -> ProbeReport {
        let finding = |index: usize| Finding {
            name: format!("probe {index}"),
            reply: if index < controls {
                Reply::Answered
            } else {
                Reply::Silent
            },
            control: index < controls,
        };
        ProbeReport {
            findings: (0..closed + controls).map(finding).collect(),
            ..ProbeReport::default()
        }
    }

    #[test]
    fn closed_probes_with_working_controls_pass() {
        assert!(matches!(
            judge(report(20, 4), Some(24)),
            Isolation::Passed(_)
        ));
    }

    #[test]
    fn one_open_path_fails_even_when_the_run_is_incomplete() {
        let mut open = report(20, 4);
        open.findings[10].reply = Reply::Answered;
        assert!(matches!(judge(open, None), Isolation::Failed(_)));
        let mut seen = report(20, 4);
        seen.connections_to_this_computer = 1;
        assert!(matches!(judge(seen, Some(24)), Isolation::Failed(_)));
    }

    #[test]
    fn silence_is_never_reported_as_success() {
        let mut deaf = report(20, 4);
        deaf.findings[0].reply = Reply::Silent;
        let mut unsent = report(20, 4);
        unsent.findings[10].reply = Reply::NotSent;
        for (report, announced) in [
            (deaf, Some(24)),
            (unsent, Some(24)),
            (report(20, 4), None),
            (report(20, 4), Some(30)),
            (report(24, 0), Some(24)),
            (report(0, 0), Some(0)),
        ] {
            assert!(matches!(
                judge(report, announced),
                Isolation::Inconclusive { .. }
            ));
        }
    }
}
