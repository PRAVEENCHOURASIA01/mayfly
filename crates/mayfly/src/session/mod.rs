pub mod claim;
pub mod courier;
mod decoy;
mod directory;
mod exports;
mod guest;
mod isolation;
mod power;
mod progress;
pub mod remote;
pub mod size;
mod socket;
pub mod state;
mod supervisor;
#[cfg(feature = "diagnostics")]
mod testing;
mod tunnel;

use std::io;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::thread::{self, JoinHandle};

use thiserror::Error;

pub use directory::{DirectoryError, SessionDirectory};
pub use supervisor::{Bridge, Plan, architecture};

use claim::{Claim, ClaimError, Leftovers};
use state::{Ending, Level, Shared, Stage, State};
use supervisor::{Event, Order, Supervisor};

use crate::release::ReleaseError;
use crate::vm::{Role, VmError};

const WAITING_EVENTS: usize = 256;

#[derive(Debug, Error)]
pub enum SessionError {
    #[error(transparent)]
    Claim(#[from] ClaimError),
    #[error(transparent)]
    Directory(#[from] DirectoryError),
    #[error(transparent)]
    Release(#[from] ReleaseError),
    #[error(transparent)]
    Machine(#[from] VmError),
    #[error("the {role} channel could not be opened: {source}")]
    Channel { role: Role, source: io::Error },
    #[error("the session could not accept commands: {0}")]
    Remote(io::Error),
    #[error("QEMU could not be prepared: {0}")]
    Hypervisor(io::Error),
    #[error("the private link did not appear: {0}")]
    Link(io::Error),
    #[error("{0}")]
    Courier(&'static str),
    #[error("{0}")]
    Renewal(String),
}

#[derive(Debug)]
pub struct Session {
    shared: Shared,
    events: SyncSender<Event>,
    worker: JoinHandle<()>,
}

impl Session {
    pub fn start(plan: Plan) -> Result<Self, SessionError> {
        let (claim, leftovers) = Claim::take(&plan.home)?;
        let state = State::new(
            plan.execution.to_string(),
            plan.size.profile,
            plan.bridge.as_ref().map(|bridge| bridge.label.clone()),
        );
        let shared = Shared::new(state);
        announce(&shared, leftovers);
        let (events, incoming) = sync_channel(WAITING_EVENTS);
        power::watch(events.clone());
        let session = Shared::clone(&shared);
        let sender = events.clone();
        let worker = thread::spawn(move || {
            let ending = match Supervisor::open(plan, claim, session.clone(), sender) {
                Ok(supervisor) => supervisor.run(&incoming),
                Err(SessionError::Release(error)) => Ending::NotVerified(error.to_string()),
                Err(error) => Ending::Failed(error.to_string()),
            };
            let mut state = session.change();
            state.ending = Some(ending);
            state.stage = Stage::Ended;
        });
        Ok(Session {
            shared,
            events,
            worker,
        })
    }

    pub fn state(&self) -> State {
        self.shared.read()
    }

    pub fn is_over(&self) -> bool {
        self.worker.is_finished()
    }

    pub fn burn(&self) {
        self.order(Order::Burn { done: None });
    }

    pub fn new_identity(&self) {
        self.order(Order::NewIdentity { done: None });
    }

    pub fn probe(&self) {
        self.order(Order::Probe { done: None });
    }

    pub fn finish(self) -> Ending {
        let Session {
            shared,
            events,
            worker,
        } = self;
        let crashed = worker.join().is_err();
        drop(events);
        let ending = shared.read().ending;
        match ending {
            Some(ending) if !crashed => ending,
            _ => Ending::Failed("the supervisor stopped unexpectedly".to_owned()),
        }
    }

    fn order(&self, order: Order) {
        self.events.send(Event::Order(order)).ok();
    }
}

fn announce(shared: &Shared, leftovers: Leftovers) {
    let what = match (leftovers.machines, leftovers.folder) {
        (0, false) => return,
        (0, true) => "Its folder was removed.".to_owned(),
        (count, _) => format!("Machines still running and now stopped: {count}."),
    };
    shared.change().notice(
        Level::Warning,
        format!("The last session did not end cleanly. {what}"),
    );
}
