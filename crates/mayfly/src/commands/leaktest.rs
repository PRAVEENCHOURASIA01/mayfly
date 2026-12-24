use std::io::{self, Write};

use super::{Outcome, print_json};
use crate::exit::Exit;
use crate::home::Home;
use crate::session::remote::Remote;
use crate::session::state::{Isolation, ProbeReport, Reply};

const LIMIT: &str = "The probes run inside the desktop, so a desktop that has been taken over could lie about them. This computer counts connections to itself on its own.";

pub fn run(json: bool) -> Outcome {
    let isolation = Remote::connect(&Home::locate()?)?.leak_test()?;
    if json {
        print_json(&isolation)?;
    } else {
        render(&isolation, &mut io::stdout().lock())?;
    }
    Ok(match isolation {
        Isolation::Passed(_) => Exit::Success,
        Isolation::Failed(_) => Exit::LeakFound,
        _ => Exit::Failure,
    })
}

fn render(isolation: &Isolation, out: &mut impl Write) -> io::Result<()> {
    let (verdict, report) = match isolation {
        Isolation::Passed(report) => ("PASS  Every direct path is closed.".to_owned(), report),
        Isolation::Failed(report) => (
            "FAIL  The desktop has a path around the Tor network. Burn this session.".to_owned(),
            report,
        ),
        Isolation::Inconclusive { reason, report } => (format!("NOT PROVED  {reason}."), report),
        Isolation::NotRun | Isolation::Running => {
            return writeln!(out, "NOT PROVED  The check did not finish.");
        }
    };
    evidence(report, out)?;
    writeln!(out)?;
    writeln!(out, "{verdict}")?;
    writeln!(out, "{LIMIT}")
}

fn evidence(report: &ProbeReport, out: &mut impl Write) -> io::Result<()> {
    for finding in &report.findings {
        let (label, state) = match (finding.control, finding.reply) {
            (true, Reply::Answered) => ("PASS", "answers, as it must"),
            (true, Reply::Silent) => ("FAIL", "gives no answer, but must"),
            (false, Reply::Silent) => ("PASS", "closed"),
            (false, Reply::Answered) => ("FAIL", "OPEN"),
            (_, Reply::NotSent) => ("FAIL", "the probe could not be sent"),
        };
        writeln!(out, "{label}  {}: {state}", finding.name)?;
    }
    writeln!(
        out,
        "{}  connections this computer received from the session: {}",
        if report.connections_to_this_computer == 0 {
            "PASS"
        } else {
            "FAIL"
        },
        report.connections_to_this_computer
    )
}
