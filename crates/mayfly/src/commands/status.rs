use std::io::{self, Write};

use super::{Outcome, print_json, size};
use crate::exit::Exit;
use crate::home::Home;
use crate::session::remote::Remote;
use crate::session::state::{Isolation, MachineFacts, Stage, State};
use crate::vm::qemu::locking::MemoryLock;

pub fn run(json: bool) -> Outcome {
    let state = Remote::connect(&Home::locate()?)?.status()?;
    if json {
        print_json(&state)?;
    } else {
        render(&state, &mut io::stdout().lock())?;
    }
    Ok(Exit::Success)
}

fn render(state: &State, out: &mut impl Write) -> io::Result<()> {
    let seconds = state.uptime_ms / 1000;
    writeln!(
        out,
        "Session    {}, open for {:02}:{:02}:{:02}, {}",
        stage(state.stage),
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60,
        state.acceleration
    )?;
    if let Some(release) = &state.release {
        writeln!(
            out,
            "Release    {} ({}), signature and hashes checked in {} ms",
            release.version, release.serial, release.checked_in_ms
        )?;
    }
    writeln!(out, "Gateway    {}", machine(&state.gateway))?;
    writeln!(out, "Desktop    {}", machine(&state.desktop))?;
    writeln!(
        out,
        "Tor        {}% {}{}",
        state.tor.percent,
        state.tor.summary,
        state
            .bridge
            .as_ref()
            .map_or(String::new(), |bridge| format!(
                ", through {bridge} bridges"
            ))
    )?;
    writeln!(out, "Circuit    {}", circuit(state))?;
    writeln!(
        out,
        "Traffic    {} received, {} sent",
        size(state.traffic.received),
        size(state.traffic.sent)
    )?;
    writeln!(out, "Isolation  {}", isolation(&state.isolation))?;
    writeln!(out, "Memory     {}", memory(&state.memory_lock))
}

pub fn stage(stage: Stage) -> &'static str {
    match stage {
        Stage::Checking => "checking the images",
        Stage::Starting => "starting",
        Stage::Ready => "ready",
        Stage::Renewing => "rebuilding the desktop",
        Stage::Ended => "ended",
    }
}

fn machine(facts: &MachineFacts) -> String {
    if !facts.running {
        return "not running".to_owned();
    }
    let used = facts
        .memory_used_mib
        .map_or(String::new(), |used| format!(", {used} MiB used"));
    let health = match (facts.reporting, facts.ready) {
        (_, true) => "ready",
        (true, false) => "starting",
        (false, false) => "running, not reporting",
    };
    format!("{health}, {} MiB{used}", facts.memory_mib)
}

pub fn circuit(state: &State) -> String {
    if state.circuit.is_empty() {
        return "none open".to_owned();
    }
    state
        .circuit
        .iter()
        .map(|relay| format!("{} {}", relay.country, relay.name))
        .collect::<Vec<_>>()
        .join(" > ")
}

pub fn isolation(isolation: &Isolation) -> String {
    match isolation {
        Isolation::NotRun => "not checked yet".to_owned(),
        Isolation::Running => "being checked".to_owned(),
        Isolation::Passed(report) => format!(
            "passed, {} probes in {} ms",
            report.findings.len(),
            report.took_ms
        ),
        Isolation::Failed(_) => "FAILED".to_owned(),
        Isolation::Inconclusive { reason, .. } => format!("NOT PROVED: {reason}"),
    }
}

pub fn memory(lock: &MemoryLock) -> String {
    match lock {
        MemoryLock::Locked => "LOCKED".to_owned(),
        MemoryLock::NotLocked { reason } => format!("NOT LOCKED: {reason}"),
    }
}
