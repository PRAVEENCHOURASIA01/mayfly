use super::theme::Ink;
use crate::session::state::{Isolation, MachineFacts, Reply, Stage, State};
use crate::vm::qemu::locking::MemoryLock;

pub const UNKNOWN: &str = "--";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fact {
    pub name: &'static str,
    pub state: String,
    pub ink: Ink,
    pub short: String,
    pub long: String,
}

fn fact(name: &'static str, state: &str, ink: Ink, short: String, long: String) -> Fact {
    Fact {
        name,
        state: state.to_owned(),
        ink,
        short,
        long,
    }
}

pub fn stage(stage: Stage) -> (&'static str, Ink) {
    match stage {
        Stage::Checking => ("CHECKING", Ink::Lamp),
        Stage::Starting => ("STARTING", Ink::Lamp),
        Stage::Ready => ("READY", Ink::Wing),
        Stage::Renewing => ("REBUILDING", Ink::Lamp),
        Stage::Ended => ("ENDED", Ink::Muted),
    }
}

pub fn clock(ms: u64) -> String {
    let seconds = ms / 1000;
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

pub fn all(state: &State) -> [Fact; 6] {
    [
        isolation(&state.isolation),
        images(state),
        memory(state),
        machine("gateway", &state.gateway),
        machine("desktop", &state.desktop),
        tor(state),
    ]
}

fn isolation(isolation: &Isolation) -> Fact {
    let name = "isolation";
    match isolation {
        Isolation::NotRun => fact(
            name,
            UNKNOWN,
            Ink::Muted,
            "not checked".to_owned(),
            "The probes start when the desktop is ready.".to_owned(),
        ),
        Isolation::Running => fact(
            name,
            "CHECKING",
            Ink::Lamp,
            "probes running".to_owned(),
            "The desktop is looking for a way out.".to_owned(),
        ),
        Isolation::Passed(report) => {
            let closed = report
                .findings
                .iter()
                .filter(|finding| !finding.control && finding.reply == Reply::Silent)
                .count();
            fact(
                name,
                "SEALED",
                Ink::Wing,
                format!("{closed} paths shut"),
                format!(
                    "{closed} direct paths were tried and got no answer. {} control probes answered, as they must. This computer counted {} connections to itself.",
                    report.findings.len() - closed,
                    report.connections_to_this_computer
                ),
            )
        }
        Isolation::Failed(_) => fact(
            name,
            "OPEN",
            Ink::Alarm,
            "burn it now".to_owned(),
            "The desktop has a path around the Tor network.".to_owned(),
        ),
        Isolation::Inconclusive { reason, .. } => fact(
            name,
            "NOT PROVED",
            Ink::Warn,
            "enter for why".to_owned(),
            format!("The check proved nothing: {reason}."),
        ),
    }
}

fn images(state: &State) -> Fact {
    let name = "images";
    match &state.release {
        None => fact(
            name,
            UNKNOWN,
            Ink::Muted,
            "being checked".to_owned(),
            "Signature and hashes are being checked.".to_owned(),
        ),
        Some(release) => fact(
            name,
            "VERIFIED",
            Ink::Wing,
            format!("in {} ms", release.checked_in_ms),
            format!(
                "Release {} ({}) with Tor Browser {}. Its signature and hashes were checked in {} ms, before anything started.",
                release.version, release.serial, release.tor_browser, release.checked_in_ms
            ),
        ),
    }
}

fn memory(state: &State) -> Fact {
    let name = "memory";
    if !state.gateway.running {
        return fact(
            name,
            UNKNOWN,
            Ink::Muted,
            "not running".to_owned(),
            "No machine is running, so there is no memory to lock.".to_owned(),
        );
    }
    match &state.memory_lock {
        MemoryLock::Locked => fact(
            name,
            "LOCKED",
            Ink::Wing,
            "not in swap".to_owned(),
            "Session memory is locked, so this computer does not write it to swap.".to_owned(),
        ),
        MemoryLock::NotLocked { reason } => fact(
            name,
            "NOT LOCKED",
            Ink::Warn,
            "enter for why".to_owned(),
            format!("Session memory may reach this computer's swap: {reason}."),
        ),
    }
}

fn machine(name: &'static str, facts: &MachineFacts) -> Fact {
    if !facts.running {
        return fact(
            name,
            UNKNOWN,
            Ink::Muted,
            "not running".to_owned(),
            "This machine is not running.".to_owned(),
        );
    }
    let used = facts
        .memory_used_mib
        .map_or(UNKNOWN.to_owned(), |used| used.to_string());
    let (state, ink) = match (facts.reporting, facts.ready, facts.ready_after_ms) {
        (_, true, _) => ("READY", Ink::Wing),
        (false, false, Some(_)) => ("SILENT", Ink::Warn),
        _ => ("STARTING", Ink::Lamp),
    };
    let since = facts.ready_after_ms.map_or(String::new(), |ready| {
        format!(
            " It was ready {:.1} s after the start.",
            ready as f64 / 1000.0
        )
    });
    fact(
        name,
        state,
        ink,
        format!("{used}/{} MiB", facts.memory_mib),
        format!(
            "It uses {used} of {} MiB of memory.{since}",
            facts.memory_mib
        ),
    )
}

fn tor(state: &State) -> Fact {
    let done = state.tor.percent == 100;
    let summary = if state.tor.summary.is_empty() {
        "not started".to_owned()
    } else {
        state.tor.summary.clone()
    };
    fact(
        "tor",
        &format!("{}%", state.tor.percent),
        if done { Ink::Wing } else { Ink::Lamp },
        summary.clone(),
        format!(
            "The Tor software reports {}%: {summary}. {}",
            state.tor.percent,
            state.bridge.as_ref().map_or(
                "It connects directly, without a bridge.".to_owned(),
                |bridge| format!("It connects through {bridge} bridges.")
            )
        ),
    )
}

pub fn role(index: usize, relays: usize, bridge: bool) -> &'static str {
    match index {
        0 if bridge => "bridge",
        0 => "entry",
        index if index + 1 == relays => "exit",
        _ => "middle",
    }
}
