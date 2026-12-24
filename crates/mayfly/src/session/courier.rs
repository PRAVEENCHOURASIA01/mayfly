use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, sync_channel};
use std::thread;
use std::time::{Duration, Instant};

use mayfly_channel::FromGuest;

use super::claim::Claim;
use super::exports::Exports;
use super::guest::Guest;
use super::supervisor::{Bridge, Event, gateway_spec, wait_for_link};
use super::tunnel::Tunnel;
use super::{SessionDirectory, SessionError, WAITING_EVENTS};
use crate::host::Host;
use crate::release::VerifiedImages;
use crate::vm::qemu::{Execution, QemuBackend};

const TOR_LIMIT: Duration = Duration::from_secs(300);
const TICK: Duration = Duration::from_millis(200);
const GATEWAY_CPUS: u32 = 2;
const DONE: u8 = 100;

#[derive(Debug)]
pub struct Courier {
    tunnel: Tunnel,
    _gateway: Guest,
    _directory: SessionDirectory,
}

#[derive(Clone, Debug)]
pub struct CourierPlan {
    pub qemu: PathBuf,
    pub execution: Execution,
    pub bridge: Option<Bridge>,
}

impl Courier {
    pub fn open(
        plan: &CourierPlan,
        images: &VerifiedImages,
        claim: &Claim,
        progress: &mut dyn FnMut(u8, &str),
    ) -> Result<Self, SessionError> {
        let folder = SessionDirectory::choose()?;
        claim.record(&folder)?;
        let directory = SessionDirectory::create_at(folder)?;
        let hypervisor = QemuBackend::new(plan.qemu.clone(), Host::CURRENT, plan.execution)
            .map_err(SessionError::Hypervisor)?;
        let spec = gateway_spec(
            plan.bridge.as_ref(),
            GATEWAY_CPUS,
            images.gateway(),
            &directory,
            false,
        );
        let (events, incoming) = sync_channel(WAITING_EVENTS);
        let mut gateway = Guest::start(
            &hypervisor,
            spec,
            &directory,
            0,
            &events,
            &Exports::default(),
        )?;
        wait_for_link(&directory, &mut gateway)?;
        wait_for_tor(&mut gateway, &incoming, progress)?;
        thread::spawn(move || incoming.iter().for_each(drop));
        let tunnel = Tunnel::open(&directory.link(), directory.path().join("proxy.sock"))
            .map_err(SessionError::Link)?;
        Ok(Courier {
            tunnel,
            _gateway: gateway,
            _directory: directory,
        })
    }

    pub fn proxy(&self) -> &Path {
        self.tunnel.path()
    }
}

fn wait_for_tor(
    gateway: &mut Guest,
    events: &Receiver<Event>,
    progress: &mut dyn FnMut(u8, &str),
) -> Result<(), SessionError> {
    let deadline = Instant::now() + TOR_LIMIT;
    while Instant::now() < deadline {
        match events.recv_timeout(TICK) {
            Ok(Event::Guest {
                message: FromGuest::Tor { percent, summary },
                ..
            }) => {
                progress(percent, summary.as_str());
                if percent == DONE {
                    return Ok(());
                }
            }
            Ok(_) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if !gateway.machine.is_running()? {
            return Err(SessionError::Courier("the gateway machine stopped"));
        }
    }
    Err(SessionError::Courier(
        "the gateway did not connect to the Tor network in time",
    ))
}
