use std::io::{self, Write};

use super::{Report, Status};

fn label(status: Status) -> &'static str {
    match status {
        Status::Pass => "PASS",
        Status::Warn => "WARN",
        Status::Fail => "FAIL",
    }
}

pub fn render(report: &Report, out: &mut impl Write) -> io::Result<()> {
    writeln!(out, "Mayfly {} on {}", report.version, report.host.label())?;
    writeln!(out)?;
    for check in &report.checks {
        writeln!(
            out,
            "{}  {}: {}",
            label(check.status),
            check.title,
            check.detail
        )?;
        if let Some(remedy) = &check.remedy {
            writeln!(out, "      {remedy}")?;
        }
    }
    writeln!(out)?;
    let verdict = if report.ready {
        "This computer can run a session."
    } else {
        "This computer cannot run a session yet. Fix each FAIL above first."
    };
    writeln!(out, "{verdict}")?;
    writeln!(out, "{}", report.limit)
}
