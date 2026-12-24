use std::io;

use super::{Outcome, print_json};
use crate::doctor;
use crate::exit::Exit;

pub fn run(json: bool) -> Outcome {
    let report = doctor::examine();
    if json {
        print_json(&report)?;
    } else {
        doctor::render(&report, &mut io::stdout().lock())?;
    }
    Ok(if report.ready {
        Exit::Success
    } else {
        Exit::HostNotReady
    })
}
