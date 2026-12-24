use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender};
use std::thread;
use std::time::{Duration, Instant};

use mayfly_channel::{ChannelError, FromGuest, GuestPath, ToGuest};

use super::claim::Claim;
use super::exports::{ExportPart, Exports};
use super::guest::Guest;
use super::isolation::ProbeRun;
use super::progress::TorProgress;
use super::remote::{Answered, Server, confirm_burned};
use super::size::{GATEWAY_MIB, Size};
use super::state::{
    Ending, Isolation, Level, MachineFacts, ReleaseFacts, Shared, Stage, TorFacts, Traffic, relays,
};
#[cfg(feature = "diagnostics")]
use super::testing;
use super::{SessionDirectory, SessionError};
use crate::home::Home;
use crate::host::{Arch, Host};
use crate::release::{History, ImageStore, Rollback, TrustedKeys, VerifiedImages, VerifiedMachine};
use crate::vm::qemu::locking::{self, MemoryLock};
use crate::vm::qemu::{Execution, QemuBackend};
use crate::vm::{MachineSpec, Network, Role, Screen, Window};

const TICK: Duration = Duration::from_millis(50);
const LINK_LIMIT: Duration = Duration::from_secs(10);
const RENEWAL_LIMIT: Duration = Duration::from_secs(25);
const PROBE_ATTEMPTS: u32 = 3;
const DONE: u8 = 100;
const MIB: u64 = 1024 * 1024;

#[derive(Debug)]
pub enum Event {
    Guest {
        role: Role,
        generation: u32,
        message: FromGuest,
    },
    Silent {
        role: Role,
        generation: u32,
        error: ChannelError,
    },
    Message {
        role: Role,
        text: String,
    },
    Order(Order),
    Power(Power),
}

#[derive(Debug)]
pub enum Order {
    Burn {
        done: Option<Sender<Answered>>,
    },
    NewIdentity {
        done: Option<Sender<Result<(), String>>>,
    },
    Probe {
        done: Option<Sender<Isolation>>,
    },
    Export {
        path: GuestPath,
        parts: SyncSender<ExportPart>,
    },
}

#[derive(Debug)]
pub enum Power {
    Sleeping { ready: Sender<()> },
    Woke { asleep: Duration },
    Unannounced,
}

#[derive(Clone, Debug)]
pub struct Bridge {
    pub label: String,
    pub credential: String,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub home: Home,
    pub keys: TrustedKeys,
    pub rollback: Rollback,
    pub size: Size,
    pub bridge: Option<Bridge>,
    pub qemu: PathBuf,
    pub execution: Execution,
    pub window: Window,
    pub keep_on_sleep: bool,
}

#[derive(Debug)]
struct Renewal {
    started: Instant,
    renewed: bool,
    replies: Vec<Sender<Result<(), String>>>,
}

#[derive(Debug)]
pub struct Supervisor {
    gateway: Guest,
    desktop: Option<Guest>,
    generation: u32,
    plan: Plan,
    images: VerifiedImages,
    hypervisor: QemuBackend,
    lock_memory: Result<(), String>,
    shared: Shared,
    events: SyncSender<Event>,
    exports: Exports,
    probes: Option<ProbeRun>,
    probe_attempts: u32,
    renewal: Option<Renewal>,
    last_traffic: Option<(Instant, u64, u64)>,
    tor_progress: TorProgress,
    last_message: Option<String>,
    burned: Vec<Sender<Answered>>,
    _server: Server,
    directory: SessionDirectory,
    _claim: Claim,
}

impl Supervisor {
    pub fn open(
        plan: Plan,
        claim: Claim,
        shared: Shared,
        events: SyncSender<Event>,
    ) -> Result<Self, SessionError> {
        let folder = SessionDirectory::choose()?;
        claim.record(&folder)?;
        let directory = SessionDirectory::create_at(folder)?;
        let server = Server::start(&directory.remote(), shared.clone(), events.clone())
            .map_err(SessionError::Remote)?;
        let images = verify(&plan, &shared)?;
        let hypervisor = QemuBackend::new(plan.qemu.clone(), Host::CURRENT, plan.execution)
            .map_err(SessionError::Hypervisor)?;
        let lock_memory = locking::allowed(u64::from(plan.size.desktop_mib) * MIB);
        {
            let mut state = shared.change();
            state.stage = Stage::Starting;
            if let Err(reason) = &lock_memory {
                state.memory_lock = MemoryLock::NotLocked {
                    reason: reason.clone(),
                };
            }
        }
        let exports = Exports::default();
        let gateway_spec = gateway_spec(
            plan.bridge.as_ref(),
            plan.size.gateway_cpus,
            images.gateway(),
            &directory,
            lock_memory.is_ok(),
        );
        let mut gateway = Guest::start(
            &hypervisor,
            gateway_spec,
            &directory,
            0,
            &events,
            &Exports::default(),
        )?;
        shared.change().gateway = MachineFacts::started(GATEWAY_MIB);
        wait_for_link(&directory, &mut gateway)?;
        let mut supervisor = Supervisor {
            gateway,
            desktop: None,
            generation: 0,
            plan,
            images,
            hypervisor,
            lock_memory,
            shared,
            events,
            exports,
            probes: None,
            probe_attempts: 0,
            renewal: None,
            last_traffic: None,
            tor_progress: TorProgress::new(Instant::now()),
            last_message: None,
            burned: Vec::new(),
            _server: server,
            directory,
            _claim: claim,
        };
        supervisor.start_desktop()?;
        if supervisor.plan.window == Window::Native {
            supervisor.shared.change().notice(
                Level::Info,
                "The desktop opens in a small window. Make it as large as you like, or start with --full-screen.",
            );
        }
        Ok(supervisor)
    }

    pub fn run(mut self, events: &Receiver<Event>) -> Ending {
        let mut checked = Instant::now();
        let ending = loop {
            let ending = match events.recv_timeout(TICK) {
                Ok(event) => self.handle(event),
                Err(RecvTimeoutError::Timeout) => Ok(None),
                Err(RecvTimeoutError::Disconnected) => Ok(Some(Ending::Burned)),
            };
            let ending = ending.and_then(|ending| match ending {
                None if checked.elapsed() >= TICK => {
                    checked = Instant::now();
                    self.check()
                }
                other => Ok(other),
            });
            match ending {
                Ok(None) => {}
                Ok(Some(ending)) => break ending,
                Err(error) => break Ending::Failed(error.to_string()),
            }
        };
        self.stop(ending)
    }

    fn stop(mut self, ending: Ending) -> Ending {
        let started = Instant::now();
        let stopped = self.kill_machines();
        let took = started.elapsed();
        {
            let mut state = self.shared.change();
            state.gateway.running = false;
            state.desktop.running = false;
            state.stopped_in_ms = u64::try_from(took.as_millis()).ok();
        }
        confirm_burned(self.burned.drain(..));
        match stopped {
            Ok(()) => ending,
            Err(error) => Ending::Failed(error.to_string()),
        }
    }

    fn kill_machines(&mut self) -> Result<(), SessionError> {
        let desktop = self
            .desktop
            .as_mut()
            .map_or(Ok(()), |desktop| desktop.machine.kill());
        self.gateway.machine.kill()?;
        Ok(desktop?)
    }

    fn handle(&mut self, event: Event) -> Result<Option<Ending>, SessionError> {
        match event {
            Event::Guest {
                role,
                generation,
                message,
            } => {
                if role == Role::Desktop && generation != self.generation {
                    return Ok(None);
                }
                self.hear(role, message)?;
                Ok(self.advance())
            }
            Event::Silent {
                role,
                generation,
                error,
            } => {
                if role == Role::Gateway || generation == self.generation {
                    self.lose_channel(role, &error);
                }
                Ok(None)
            }
            Event::Message { role, text } => {
                self.last_message = Some(format!("{role}: {text}"));
                Ok(None)
            }
            Event::Order(order) => self.obey(order),
            Event::Power(power) => Ok(self.power(power)),
        }
    }

    fn hear(&mut self, role: Role, message: FromGuest) -> Result<(), SessionError> {
        match message {
            FromGuest::Hello(_) => {
                self.facts(role, |facts| facts.reporting = true);
                self.confirm_lock();
            }
            FromGuest::Health(health) => {
                let mut state = self.shared.change();
                let uptime = state.uptime_ms;
                match role {
                    Role::Gateway => state.gateway.update(health, uptime),
                    Role::Desktop => state.desktop.update(health, uptime),
                }
            }
            FromGuest::Tor { percent, summary } => {
                self.tor_progress.reached(percent, Instant::now());
                self.shared.change().tor = TorFacts {
                    percent,
                    summary: summary.to_string(),
                };
            }
            FromGuest::Circuit(circuit) => self.shared.change().circuit = relays(circuit),
            FromGuest::Traffic { received, sent } => self.count_traffic(received, sent),
            FromGuest::CircuitsRenewed => {
                let waiting = self
                    .renewal
                    .as_mut()
                    .filter(|renewal| !renewal.renewed)
                    .map(|renewal| renewal.renewed = true);
                if waiting.is_some() {
                    self.start_desktop()?;
                }
            }
            FromGuest::Probe(probe) => {
                if let Some(run) = &mut self.probes {
                    run.add(&probe);
                }
            }
            FromGuest::ProbesDone { count } => self.finish_probes(Some(count)),
            FromGuest::ExportStart { .. }
            | FromGuest::ExportData(_)
            | FromGuest::ExportEnd
            | FromGuest::ExportRefused(_) => {}
        }
        Ok(())
    }

    fn advance(&mut self) -> Option<Ending> {
        let (tor, gateway_ready, desktop_ready, isolation) = {
            let state = self.shared.change();
            (
                state.tor.percent,
                state.gateway.ready,
                state.desktop.ready,
                state.isolation.clone(),
            )
        };
        match isolation {
            Isolation::Failed(_) => return Some(Ending::LeakFound),
            Isolation::NotRun if desktop_ready && tor > 0 && self.probes.is_none() => {
                self.start_probes(Vec::new());
            }
            Isolation::Passed(_) if gateway_ready && desktop_ready && tor == DONE => {
                let mut state = self.shared.change();
                if matches!(state.stage, Stage::Starting | Stage::Renewing) {
                    state.stage = Stage::Ready;
                    drop(state);
                    self.finish_renewal(&Ok(()));
                }
            }
            _ => {}
        }
        None
    }

    fn check(&mut self) -> Result<Option<Ending>, SessionError> {
        if !self.gateway.machine.is_running()? {
            return Ok(Some(Ending::Failed(
                self.explain("the gateway machine stopped"),
            )));
        }
        let desktop_runs = match &mut self.desktop {
            Some(desktop) => desktop.machine.is_running()?,
            None => true,
        };
        if !desktop_runs {
            let was_ready = self.shared.change().desktop.ready_after_ms.is_some();
            return Ok(Some(if was_ready {
                Ending::DesktopClosed
            } else {
                Ending::Failed(self.explain("the desktop machine stopped while it was starting"))
            }));
        }
        if self.probes.as_ref().is_some_and(ProbeRun::is_late) {
            self.finish_probes(None);
        }
        if self.tor_progress.stalled(Instant::now()) {
            self.shared.change().notice(
                Level::Warning,
                "The Tor software has made no progress for a minute. The relay it chose may have stopped answering, and it waits up to 5 minutes before it tries another. To get other relays at once, quit and start again.",
            );
        }
        let renewal_is_late = self
            .renewal
            .as_ref()
            .is_some_and(|renewal| !renewal.renewed && renewal.started.elapsed() > RENEWAL_LIMIT);
        if renewal_is_late {
            let reason = "the gateway did not confirm new circuits".to_owned();
            self.finish_renewal(&Err(reason.clone()));
            return Ok(Some(Ending::Failed(reason)));
        }
        Ok(self.advance())
    }

    fn obey(&mut self, order: Order) -> Result<Option<Ending>, SessionError> {
        match order {
            Order::Burn { done } => {
                self.burned.extend(done);
                return Ok(Some(Ending::Burned));
            }
            Order::NewIdentity { done } => self.renew(done)?,
            Order::Probe { done } => match &mut self.probes {
                Some(run) => run.replies.extend(done),
                None => self.start_probes(done.into_iter().collect()),
            },
            Order::Export { path, parts } => self.export(path, parts),
        }
        Ok(None)
    }

    fn power(&mut self, power: Power) -> Option<Ending> {
        let keep = self.plan.keep_on_sleep;
        match power {
            Power::Sleeping { ready } => {
                if !keep && let Err(error) = self.kill_machines() {
                    self.shared.change().notice(
                        Level::Error,
                        format!("The machines could not be stopped before sleep: {error}."),
                    );
                }
                ready.send(()).ok();
            }
            Power::Unannounced => {
                self.shared.change().notice(
                    Level::Warning,
                    "macOS does not announce sleep to Mayfly. A session can only be burned after the computer wakes.",
                );
                return None;
            }
            Power::Woke { asleep } => self.shared.change().notice(
                Level::Warning,
                format!(
                    "This computer slept for {} s. Session memory may have been written to its disk.",
                    asleep.as_secs()
                ),
            ),
        }
        (!keep).then_some(Ending::ComputerSlept)
    }

    fn renew(&mut self, done: Option<Sender<Result<(), String>>>) -> Result<(), SessionError> {
        if let Some(renewal) = &mut self.renewal {
            renewal.replies.extend(done);
            return Ok(());
        }
        if let Some(mut desktop) = self.desktop.take() {
            desktop.machine.kill()?;
        }
        self.generation += 1;
        self.probes = None;
        self.renewal = Some(Renewal {
            started: Instant::now(),
            renewed: false,
            replies: done.into_iter().collect(),
        });
        {
            let mut state = self.shared.change();
            state.stage = Stage::Renewing;
            state.desktop = MachineFacts::default();
            state.circuit.clear();
            state.isolation = Isolation::NotRun;
        }
        if let Err(error) = self.gateway.send(&ToGuest::RenewCircuits) {
            let reason = format!("the gateway could not be asked for new circuits: {error}");
            self.finish_renewal(&Err(reason.clone()));
            return Err(SessionError::Renewal(reason));
        }
        Ok(())
    }

    fn finish_renewal(&mut self, outcome: &Result<(), String>) {
        for reply in self
            .renewal
            .take()
            .into_iter()
            .flat_map(|renewal| renewal.replies)
        {
            reply.send(outcome.clone()).ok();
        }
    }

    fn start_desktop(&mut self) -> Result<(), SessionError> {
        let memory = self.plan.size.desktop_mib;
        let spec = desktop_spec(
            &self.plan,
            self.images.desktop(),
            &self.directory,
            self.lock_memory.is_ok(),
        );
        self.probe_attempts = 0;
        self.desktop = Some(Guest::start(
            &self.hypervisor,
            spec,
            &self.directory,
            self.generation,
            &self.events,
            &self.exports,
        )?);
        self.shared.change().desktop = MachineFacts::started(memory);
        Ok(())
    }

    fn start_probes(&mut self, replies: Vec<Sender<Isolation>>) {
        let started = ProbeRun::start(replies).map(|run| {
            let request = ToGuest::RunProbes {
                address: run.decoy.lan,
                port: run.decoy.port,
            };
            let sent = match &self.desktop {
                Some(desktop) => desktop.send(&request),
                None => Err(ChannelError::Closed),
            };
            (run, sent)
        });
        self.probe_attempts += 1;
        match started {
            Ok((run, Ok(()))) => {
                self.probes = Some(run);
                self.shared.change().isolation = Isolation::Running;
            }
            Ok((run, Err(_))) => {
                let verdict = run.finish(None);
                self.settle(verdict);
            }
            Err(error) => {
                let mut state = self.shared.change();
                state.isolation = Isolation::Inconclusive {
                    reason: format!("the probe listener could not start: {error}"),
                    report: super::state::ProbeReport::default(),
                };
            }
        }
    }

    fn finish_probes(&mut self, announced: Option<u16>) {
        if let Some(run) = self.probes.take() {
            let verdict = run.finish(announced);
            self.settle(verdict);
        }
    }

    fn settle(&mut self, verdict: Isolation) {
        let mut state = self.shared.change();
        state.isolation = match verdict {
            Isolation::Inconclusive { reason, report } => {
                state.notice(
                    Level::Error,
                    format!("The isolation check proved nothing: {reason}."),
                );
                if self.probe_attempts < PROBE_ATTEMPTS {
                    Isolation::NotRun
                } else {
                    Isolation::Inconclusive { reason, report }
                }
            }
            settled => settled,
        };
    }

    fn export(&mut self, path: GuestPath, parts: SyncSender<ExportPart>) {
        let limit = u64::from(self.plan.size.desktop_mib) * MIB;
        if !self.exports.expect(parts.clone(), limit) {
            let busy = ExportPart::Refused(mayfly_channel::ExportRefusal::Busy);
            parts.try_send(busy).ok();
            return;
        }
        let sent = match &self.desktop {
            Some(desktop) => desktop.send(&ToGuest::Export(path)),
            None => Err(ChannelError::Closed),
        };
        if sent.is_err() {
            self.exports.abandon();
        }
    }

    fn count_traffic(&mut self, received: u64, sent: u64) {
        let now = Instant::now();
        let (received_per_second, sent_per_second) = match self.last_traffic {
            Some((before, was_received, was_sent)) => {
                let elapsed = now.duration_since(before).as_secs_f64().max(0.001);
                let rate = |now: u64, was: u64| (now.saturating_sub(was) as f64 / elapsed) as u64;
                (rate(received, was_received), rate(sent, was_sent))
            }
            None => (0, 0),
        };
        self.last_traffic = Some((now, received, sent));
        let mut state = self.shared.change();
        state.traffic = Traffic {
            received,
            sent,
            received_per_second,
            sent_per_second,
            reports: state.traffic.reports + 1,
        };
    }

    fn lose_channel(&mut self, role: Role, error: &ChannelError) {
        self.facts(role, |facts| {
            facts.reporting = false;
            facts.ready = false;
        });
        if matches!(error, ChannelError::Closed | ChannelError::Io(_)) {
            return;
        }
        self.shared.change().notice(
            Level::Error,
            format!(
                "The {role} machine broke the channel rules ({error}). Treat it as compromised and burn the session."
            ),
        );
    }

    fn confirm_lock(&mut self) {
        if self.lock_memory.is_err() {
            return;
        }
        let gateway = locking::confirm(
            self.gateway.machine.process_id(),
            u64::from(GATEWAY_MIB) * MIB,
        );
        let desktop = self.desktop.as_ref().map(|desktop| {
            locking::confirm(
                desktop.machine.process_id(),
                u64::from(self.plan.size.desktop_mib) * MIB,
            )
        });
        self.shared.change().memory_lock = match (gateway, desktop) {
            (MemoryLock::Locked, Some(desktop)) => desktop,
            (gateway, _) => gateway,
        };
    }

    fn facts(&self, role: Role, change: impl FnOnce(&mut MachineFacts)) {
        let mut state = self.shared.change();
        change(match role {
            Role::Gateway => &mut state.gateway,
            Role::Desktop => &mut state.desktop,
        });
    }

    fn explain(&self, what: &str) -> String {
        match &self.last_message {
            Some(message) => format!("{what}. Last message from the {message}"),
            None => what.to_owned(),
        }
    }
}

fn verify(plan: &Plan, shared: &Shared) -> Result<VerifiedImages, SessionError> {
    let started = Instant::now();
    let store = ImageStore::new(plan.home.images(), architecture());
    let images = store.verify(&plan.keys, &History::at(plan.home.history()), plan.rollback)?;
    let manifest = images.manifest();
    shared.change().release = Some(ReleaseFacts {
        version: manifest.version.clone(),
        serial: manifest.serial.0,
        tor_browser: manifest.tor_browser.clone(),
        checked_in_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
    });
    Ok(images)
}

pub fn architecture() -> &'static str {
    match Host::CURRENT.arch {
        Arch::Arm64 => "arm64",
        Arch::X86_64 => "x86-64",
    }
}

pub fn wait_for_link(
    directory: &SessionDirectory,
    gateway: &mut Guest,
) -> Result<(), SessionError> {
    let link = directory.link();
    let deadline = Instant::now() + LINK_LIMIT;
    while !link.exists() {
        if !gateway.machine.is_running()? || Instant::now() > deadline {
            return Err(SessionError::Link(io::ErrorKind::TimedOut.into()));
        }
        thread::sleep(Duration::from_millis(1));
    }
    Ok(())
}

pub fn gateway_spec(
    bridge: Option<&Bridge>,
    cpus: u32,
    files: VerifiedMachine,
    directory: &SessionDirectory,
    lock_memory: bool,
) -> MachineSpec {
    let network = Network::Gateway {
        link: directory.link(),
    };
    MachineSpec {
        bridges: bridge.map(|bridge| bridge.credential.clone()),
        ..spec(network, files, directory, GATEWAY_MIB, cpus, lock_memory)
    }
}

fn desktop_spec(
    plan: &Plan,
    files: VerifiedMachine,
    directory: &SessionDirectory,
    lock_memory: bool,
) -> MachineSpec {
    let network = Network::Desktop {
        link: directory.link(),
    };
    MachineSpec {
        screen: Some(Screen::standard(plan.window)),
        ..spec(
            network,
            files,
            directory,
            plan.size.desktop_mib,
            plan.size.desktop_cpus,
            lock_memory,
        )
    }
}

fn spec(
    network: Network,
    files: VerifiedMachine,
    #[cfg_attr(not(feature = "diagnostics"), allow(unused_variables))] directory: &SessionDirectory,
    memory_mib: u32,
    cpus: u32,
    lock_memory: bool,
) -> MachineSpec {
    #[cfg(feature = "diagnostics")]
    let (command_line, diagnostics) =
        testing::consoles(files.command_line, network.role(), directory);
    #[cfg(not(feature = "diagnostics"))]
    let command_line = files.command_line;
    MachineSpec {
        network,
        memory_mib,
        cpus,
        kernel: files.kernel,
        initrd: files.initrd,
        command_line,
        root_image: Some(files.image),
        bridges: None,
        screen: None,
        channel: None,
        lock_memory,
        #[cfg(feature = "diagnostics")]
        diagnostics,
    }
}
