use std::io::{BufRead, BufReader, Read};
use std::process::ChildStderr;
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use mayfly_channel::{ChannelError, FrameReader, FromGuest, ToGuest, write_frame};

use super::exports::{Exports, Violation};
use super::socket::{OnePeer, Stream};
use super::supervisor::Event;
use super::{SessionDirectory, SessionError};
use crate::vm::{Hypervisor, Machine, MachineSpec, Role};

const JOIN_LIMIT: Duration = Duration::from_secs(20);
const SEND_LIMIT: Duration = Duration::from_secs(2);
const LONGEST_MESSAGE: u64 = 400;
const MOST_MESSAGES: usize = 20;

#[derive(Debug)]
pub struct Guest {
    pub machine: Box<dyn Machine>,
    channel: Arc<Mutex<Option<Stream>>>,
}

impl Guest {
    pub fn start(
        hypervisor: &dyn Hypervisor,
        mut spec: MachineSpec,
        directory: &SessionDirectory,
        generation: u32,
        events: &SyncSender<Event>,
        exports: &Exports,
    ) -> Result<Self, SessionError> {
        let role = spec.network.role();
        let path = directory.channel(role);
        let peer = OnePeer::bind(&path).map_err(|source| SessionError::Channel { role, source })?;
        spec.channel = Some(path);
        let mut machine = hypervisor.start(&spec)?;
        let identity = Identity { role, generation };
        if let Some(output) = machine.messages() {
            relay_messages(output, identity, events.clone());
        }
        let channel = Arc::new(Mutex::new(None));
        listen(
            peer,
            Arc::clone(&channel),
            identity,
            events.clone(),
            exports.clone(),
        );
        Ok(Guest { machine, channel })
    }

    pub fn send(&self, message: &ToGuest) -> Result<(), ChannelError> {
        let mut channel = self.channel.lock().unwrap_or_else(PoisonError::into_inner);
        let stream = channel.as_mut().ok_or(ChannelError::Closed)?;
        write_frame(stream, message)
    }
}

#[derive(Clone, Copy, Debug)]
struct Identity {
    role: Role,
    generation: u32,
}

fn listen(
    peer: OnePeer,
    channel: Arc<Mutex<Option<Stream>>>,
    identity: Identity,
    events: SyncSender<Event>,
    exports: Exports,
) {
    let Identity { role, generation } = identity;
    thread::spawn(move || {
        let outcome =
            join(peer, &channel).and_then(|stream| read_all(stream, identity, &events, &exports));
        channel
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if role == Role::Desktop {
            exports.abandon();
        }
        if let Err(error) = outcome {
            events
                .send(Event::Silent {
                    role,
                    generation,
                    error,
                })
                .ok();
        }
    });
}

fn join(peer: OnePeer, channel: &Mutex<Option<Stream>>) -> Result<Stream, ChannelError> {
    let stream = peer.accept(JOIN_LIMIT)?;
    let writer = stream.try_clone()?;
    writer.set_write_timeout(Some(SEND_LIMIT))?;
    *channel.lock().unwrap_or_else(PoisonError::into_inner) = Some(writer);
    Ok(stream)
}

fn read_all(
    stream: Stream,
    identity: Identity,
    events: &SyncSender<Event>,
    exports: &Exports,
) -> Result<(), ChannelError> {
    let Identity { role, generation } = identity;
    let mut input = FrameReader::new(BufReader::new(stream));
    loop {
        let message: FromGuest = input.read()?;
        let message = match role {
            Role::Desktop => exports
                .route(message)
                .map_err(|Violation| ChannelError::Malformed("a file nobody asked for"))?,
            Role::Gateway => Some(message),
        };
        let Some(message) = message else { continue };
        if !may_send(role, &message) {
            return Err(ChannelError::Malformed(
                "a message this machine must not send",
            ));
        }
        let event = Event::Guest {
            role,
            generation,
            message,
        };
        if events.send(event).is_err() {
            return Ok(());
        }
    }
}

fn may_send(role: Role, message: &FromGuest) -> bool {
    match message {
        FromGuest::Hello(claimed) => matches!(
            (role, claimed),
            (Role::Gateway, mayfly_channel::Role::Gateway)
                | (Role::Desktop, mayfly_channel::Role::Desktop)
        ),
        FromGuest::Health(_) => true,
        FromGuest::Tor { .. }
        | FromGuest::Circuit(_)
        | FromGuest::Traffic { .. }
        | FromGuest::CircuitsRenewed => role == Role::Gateway,
        FromGuest::Probe(_) | FromGuest::ProbesDone { .. } => role == Role::Desktop,
        FromGuest::ExportStart { .. }
        | FromGuest::ExportData(_)
        | FromGuest::ExportEnd
        | FromGuest::ExportRefused(_) => false,
    }
}

fn relay_messages(output: ChildStderr, identity: Identity, events: SyncSender<Event>) {
    thread::spawn(move || {
        let mut output = BufReader::new(output);
        let mut sent = 0;
        loop {
            let mut line = Vec::new();
            let read = (&mut output)
                .take(LONGEST_MESSAGE)
                .read_until(b'\n', &mut line);
            if !matches!(read, Ok(count) if count > 0) {
                return;
            }
            let text: String = String::from_utf8_lossy(&line)
                .chars()
                .filter(|letter| !letter.is_control())
                .collect();
            if sent < MOST_MESSAGES && !text.trim().is_empty() {
                sent += 1;
                let event = Event::Message {
                    role: identity.role,
                    text,
                };
                if events.send(event).is_err() {
                    return;
                }
            }
        }
    });
}
