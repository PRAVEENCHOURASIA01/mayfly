use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use mayfly_channel::{Circuit, Health};
use serde::{Deserialize, Serialize};

use super::size::Profile;
use crate::vm::qemu::locking::MemoryLock;

const MOST_NOTICES: usize = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Checking,
    Starting,
    Ready,
    Renewing,
    Ended,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseFacts {
    pub version: String,
    pub serial: u64,
    pub tor_browser: String,
    pub checked_in_ms: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MachineFacts {
    pub running: bool,
    pub reporting: bool,
    pub ready: bool,
    pub ready_after_ms: Option<u64>,
    pub memory_mib: u32,
    pub memory_used_mib: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TorFacts {
    pub percent: u8,
    pub summary: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayFacts {
    pub name: String,
    pub country: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Traffic {
    pub received: u64,
    pub sent: u64,
    pub received_per_second: u64,
    pub sent_per_second: u64,
    pub reports: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reply {
    Silent,
    Answered,
    NotSent,
}

impl From<mayfly_channel::Reply> for Reply {
    fn from(reply: mayfly_channel::Reply) -> Self {
        match reply {
            mayfly_channel::Reply::Silent => Reply::Silent,
            mayfly_channel::Reply::Answered => Reply::Answered,
            mayfly_channel::Reply::NotSent => Reply::NotSent,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    pub name: String,
    pub reply: Reply,
    pub control: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProbeReport {
    pub findings: Vec<Finding>,
    pub connections_to_this_computer: u32,
    pub took_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "result")]
pub enum Isolation {
    NotRun,
    Running,
    Passed(ProbeReport),
    Failed(ProbeReport),
    Inconclusive { reason: String, report: ProbeReport },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notice {
    pub number: u64,
    pub at_ms: u64,
    pub level: Level,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "reason", content = "detail")]
pub enum Ending {
    Burned,
    DesktopClosed,
    ComputerSlept,
    LeakFound,
    NotVerified(String),
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub stage: Stage,
    pub uptime_ms: u64,
    pub acceleration: String,
    pub profile: Profile,
    pub release: Option<ReleaseFacts>,
    pub gateway: MachineFacts,
    pub desktop: MachineFacts,
    pub tor: TorFacts,
    pub bridge: Option<String>,
    pub circuit: Vec<RelayFacts>,
    pub traffic: Traffic,
    pub isolation: Isolation,
    pub memory_lock: MemoryLock,
    pub notices: VecDeque<Notice>,
    pub ending: Option<Ending>,
    pub stopped_in_ms: Option<u64>,
}

impl State {
    pub fn new(acceleration: String, profile: Profile, bridge: Option<String>) -> Self {
        State {
            stage: Stage::Checking,
            uptime_ms: 0,
            acceleration,
            profile,
            release: None,
            gateway: MachineFacts::default(),
            desktop: MachineFacts::default(),
            tor: TorFacts::default(),
            bridge,
            circuit: Vec::new(),
            traffic: Traffic::default(),
            isolation: Isolation::NotRun,
            memory_lock: MemoryLock::NotLocked {
                reason: "the machines have not started".to_owned(),
            },
            notices: VecDeque::new(),
            ending: None,
            stopped_in_ms: None,
        }
    }

    pub fn notice(&mut self, level: Level, text: impl Into<String>) {
        let number = self.notices.back().map_or(1, |last| last.number + 1);
        if self.notices.len() == MOST_NOTICES {
            self.notices.pop_front();
        }
        self.notices.push_back(Notice {
            number,
            at_ms: self.uptime_ms,
            level,
            text: text.into(),
        });
    }
}

impl MachineFacts {
    pub fn started(memory_mib: u32) -> Self {
        MachineFacts {
            running: true,
            memory_mib,
            ..MachineFacts::default()
        }
    }

    pub fn update(&mut self, health: Health, uptime_ms: u64) {
        self.reporting = true;
        self.memory_used_mib = health
            .memory_total
            .checked_sub(health.memory_available)
            .map(|bytes| bytes / (1024 * 1024))
            .filter(|used| *used <= u64::from(self.memory_mib));
        if health.ready && !self.ready {
            self.ready_after_ms.get_or_insert(uptime_ms);
        }
        self.ready = health.ready;
    }
}

pub fn relays(circuit: Circuit) -> Vec<RelayFacts> {
    circuit
        .relays
        .into_iter()
        .map(|relay| RelayFacts {
            name: relay.name.to_string(),
            country: relay.country.to_string(),
        })
        .collect()
}

#[derive(Clone, Debug)]
pub struct Shared {
    state: Arc<Mutex<State>>,
    started: Instant,
}

impl Shared {
    pub fn new(state: State) -> Self {
        Shared {
            state: Arc::new(Mutex::new(state)),
            started: Instant::now(),
        }
    }

    pub fn change(&self) -> MutexGuard<'_, State> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.stage != Stage::Ended {
            state.uptime_ms = self.uptime_ms();
        }
        state
    }

    pub fn read(&self) -> State {
        self.change().clone()
    }

    fn uptime_ms(&self) -> u64 {
        u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> State {
        State::new("HVF".to_owned(), Profile::Full, None)
    }

    #[test]
    fn notices_are_numbered_and_limited() {
        let mut state = state();
        for number in 0..80 {
            state.notice(Level::Info, format!("{number}"));
        }
        assert_eq!(state.notices.len(), MOST_NOTICES);
        assert_eq!(state.notices.back().unwrap().number, 80);
    }

    #[test]
    fn a_state_survives_the_trip_to_another_program() {
        let mut state = state();
        state.isolation = Isolation::Inconclusive {
            reason: "no answer".to_owned(),
            report: ProbeReport::default(),
        };
        state.ending = Some(Ending::Failed("x".to_owned()));
        state.notice(Level::Warning, "careful");
        let text = serde_json::to_string(&state).unwrap();
        assert_eq!(serde_json::from_str::<State>(&text).unwrap(), state);
    }

    #[test]
    fn a_guest_cannot_break_the_memory_figure() {
        let mut facts = MachineFacts::started(512);
        let health = Health {
            ready: true,
            uptime_seconds: 1,
            memory_total: 1,
            memory_available: u64::MAX,
        };
        facts.update(health, 900);
        facts.update(health, 1900);
        assert_eq!(facts.memory_used_mib, None);
        let more_than_it_has = Health {
            memory_total: u64::MAX,
            memory_available: 0,
            ..health
        };
        facts.update(more_than_it_has, 2900);
        assert_eq!(facts.memory_used_mib, None);
        assert_eq!(facts.ready_after_ms, Some(900));
    }
}
