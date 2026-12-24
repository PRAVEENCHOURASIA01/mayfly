use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender, SyncSender, sync_channel};
use std::thread;
use std::time::Duration;

use mayfly_channel::{
    ChannelError, ExportRefusal, FrameReader, GuestPath, LONGEST_PAYLOAD, Message, write_frame,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::claim::{self, ClaimError};
use super::directory::remote_socket;
use super::exports::ExportPart;
use super::socket::{Listener, Stream};
use super::state::{Isolation, Level, Shared, State};
use super::supervisor::{Event, Order};
use crate::home::Home;
use crate::trouble;

const REQUEST_LIMIT: Duration = Duration::from_secs(5);
const BURN_LIMIT: Duration = Duration::from_secs(2);
const ANSWER_LIMIT: Duration = Duration::from_secs(180);
const ANSWERED_LIMIT: Duration = Duration::from_secs(1);
const PAUSE: Duration = Duration::from_millis(10);
const WAITING_PARTS: usize = 8;

#[derive(Clone, Debug)]
pub struct Answered(#[expect(dead_code, reason = "dropping it is the signal")] Sender<()>);

pub fn confirm_burned(waiting: impl Iterator<Item = Sender<Answered>>) {
    let (receipt, all_answered) = mpsc::channel();
    for done in waiting {
        done.send(Answered(receipt.clone())).ok();
    }
    drop(receipt);
    all_answered.recv_timeout(ANSWERED_LIMIT).ok();
}

#[derive(Debug, Error)]
pub enum RemoteError {
    #[error("no session is running")]
    NoSession,
    #[error(transparent)]
    Claim(#[from] ClaimError),
    #[error("the running session could not be reached: {0}")]
    Unreachable(io::Error),
    #[error("the running session stopped answering: {0}")]
    Broken(#[from] ChannelError),
    #[error("the running session gave an answer that does not fit the question")]
    Confused,
    #[error("{0}")]
    Refused(String),
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "ask")]
enum Request {
    Status,
    Burn,
    NewIdentity,
    LeakTest,
    Export { path: String },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "answer", content = "content")]
enum Answer {
    Status(Box<State>),
    Done,
    Isolation(Isolation),
    FileStart(u64),
    FileEnd,
    Refused(String),
}

#[derive(Debug)]
enum Parcel {
    Json(Vec<u8>),
    Data(Vec<u8>),
}

impl Message for Parcel {
    fn encode(&self) -> (u8, Vec<u8>) {
        match self {
            Parcel::Json(bytes) => (1, bytes.clone()),
            Parcel::Data(bytes) => (2, bytes.clone()),
        }
    }

    fn decode(kind: u8, payload: &[u8]) -> Result<Self, ChannelError> {
        match kind {
            1 => Ok(Parcel::Json(payload.to_vec())),
            2 => Ok(Parcel::Data(payload.to_vec())),
            other => Err(ChannelError::Kind(other)),
        }
    }
}

fn send(stream: &mut Stream, value: &impl Serialize) -> Result<(), ChannelError> {
    let text = serde_json::to_vec(value).map_err(io::Error::from)?;
    if text.len() > LONGEST_PAYLOAD {
        return Err(ChannelError::Malformed("an answer is too long"));
    }
    write_frame(stream, &Parcel::Json(text))
}

fn receive<T: DeserializeOwned>(input: &mut FrameReader<Stream>) -> Result<T, ChannelError> {
    match input.read()? {
        Parcel::Json(text) => {
            serde_json::from_slice(&text).map_err(|_| ChannelError::Malformed("unknown wording"))
        }
        Parcel::Data(_) => Err(ChannelError::Malformed("data without a question")),
    }
}

#[derive(Debug)]
pub struct Server {
    path: PathBuf,
    stop: Arc<AtomicBool>,
}

impl Server {
    pub fn start(path: &Path, shared: Shared, events: SyncSender<Event>) -> io::Result<Self> {
        let listener = Listener::bind(path)?;
        listener.set_nonblocking(true)?;
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);
        thread::spawn(move || {
            while !stopped.load(Ordering::Acquire) {
                let Ok((stream, _)) = listener.accept() else {
                    thread::sleep(PAUSE);
                    continue;
                };
                let shared = shared.clone();
                let events = events.clone();
                thread::spawn(move || {
                    if let Err(error) = answer(stream, &shared, &events)
                        && !matches!(error, ChannelError::Closed | ChannelError::Io(_))
                    {
                        shared.change().notice(
                            Level::Warning,
                            format!("A request from another program was refused: {error}."),
                        );
                    }
                });
            }
        });
        Ok(Server {
            path: path.to_owned(),
            stop,
        })
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Err(error) = std::fs::remove_file(&self.path)
            && error.kind() != io::ErrorKind::NotFound
        {
            trouble::report(format_args!(
                "{} could not be removed: {error}",
                self.path.display()
            ));
        }
    }
}

fn answer(
    mut stream: Stream,
    shared: &Shared,
    events: &SyncSender<Event>,
) -> Result<(), ChannelError> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(REQUEST_LIMIT))?;
    stream.set_write_timeout(Some(ANSWER_LIMIT))?;
    let mut input = FrameReader::new(stream.try_clone()?);
    let over = |_| Answer::Refused("the session is ending".to_owned());
    let order = |order: Order| events.send(Event::Order(order)).ok();
    let reply = match receive(&mut input)? {
        Request::Status => Answer::Status(Box::new(shared.read())),
        Request::Burn => {
            let (done, wait) = mpsc::channel();
            order(Order::Burn { done: Some(done) });
            let receipt = wait.recv_timeout(ANSWER_LIMIT);
            let sent = send(&mut stream, &Answer::Done);
            drop(receipt);
            return sent;
        }
        Request::NewIdentity => {
            let (done, wait) = mpsc::channel();
            order(Order::NewIdentity { done: Some(done) });
            match wait.recv_timeout(ANSWER_LIMIT) {
                Ok(Ok(())) => Answer::Done,
                Ok(Err(reason)) => Answer::Refused(reason),
                Err(error) => over(error),
            }
        }
        Request::LeakTest => {
            let (done, wait) = mpsc::channel();
            order(Order::Probe { done: Some(done) });
            wait.recv_timeout(ANSWER_LIMIT)
                .map_or_else(over, Answer::Isolation)
        }
        Request::Export { path } => return export(&mut stream, &path, events),
    };
    send(&mut stream, &reply)
}

fn export(stream: &mut Stream, path: &str, events: &SyncSender<Event>) -> Result<(), ChannelError> {
    let path = match GuestPath::new(path) {
        Ok(path) => path,
        Err(error) => return send(stream, &Answer::Refused(error.to_string())),
    };
    let (parts, incoming) = sync_channel(WAITING_PARTS);
    events
        .send(Event::Order(Order::Export { path, parts }))
        .map_err(|_| ChannelError::Closed)?;
    for part in incoming {
        match part {
            ExportPart::Start(size) => send(stream, &Answer::FileStart(size))?,
            ExportPart::Data(bytes) => write_frame(stream, &Parcel::Data(bytes))?,
            ExportPart::End => return send(stream, &Answer::FileEnd),
            ExportPart::Refused(reason) => {
                return send(stream, &Answer::Refused(explain(reason).to_owned()));
            }
            ExportPart::Broken => {
                return send(
                    stream,
                    &Answer::Refused("the desktop stopped sending the file".to_owned()),
                );
            }
        }
    }
    Err(ChannelError::Closed)
}

fn explain(refusal: ExportRefusal) -> &'static str {
    match refusal {
        ExportRefusal::Missing => "the desktop has no such file",
        ExportRefusal::NotAFile => "that path is not a regular file",
        ExportRefusal::Unreadable => "the desktop could not read that file",
        ExportRefusal::Changed => "the file changed while it was being read. Try again",
        ExportRefusal::Busy => "another export is still running",
    }
}

#[derive(Debug)]
pub struct Remote {
    stream: Stream,
    input: FrameReader<Stream>,
}

impl Remote {
    pub fn connect(home: &Home) -> Result<Self, RemoteError> {
        let folder = claim::running_folder(home)?.ok_or(RemoteError::NoSession)?;
        let stream = Stream::connect(remote_socket(&folder)).map_err(RemoteError::Unreachable)?;
        let input = stream
            .set_read_timeout(Some(ANSWER_LIMIT))
            .and_then(|()| stream.try_clone())
            .map_err(RemoteError::Unreachable)?;
        Ok(Remote {
            stream,
            input: FrameReader::new(input),
        })
    }

    pub fn status(mut self) -> Result<State, RemoteError> {
        match self.ask(&Request::Status)? {
            Answer::Status(state) => Ok(*state),
            _ => Err(RemoteError::Confused),
        }
    }

    pub fn burn(mut self) -> Result<(), RemoteError> {
        self.stream
            .set_read_timeout(Some(BURN_LIMIT))
            .map_err(RemoteError::Unreachable)?;
        self.expect_done(&Request::Burn)
    }

    pub fn new_identity(mut self) -> Result<(), RemoteError> {
        self.expect_done(&Request::NewIdentity)
    }

    pub fn leak_test(mut self) -> Result<Isolation, RemoteError> {
        match self.ask(&Request::LeakTest)? {
            Answer::Isolation(isolation) => Ok(isolation),
            _ => Err(RemoteError::Confused),
        }
    }

    pub fn export(mut self, path: &str) -> Result<IncomingFile, RemoteError> {
        let request = Request::Export {
            path: path.to_owned(),
        };
        match self.ask(&request)? {
            Answer::FileStart(size) => Ok(IncomingFile {
                size,
                input: self.input,
                block: Vec::new(),
                used: 0,
                finished: false,
            }),
            _ => Err(RemoteError::Confused),
        }
    }

    fn expect_done(&mut self, request: &Request) -> Result<(), RemoteError> {
        match self.ask(request)? {
            Answer::Done => Ok(()),
            _ => Err(RemoteError::Confused),
        }
    }

    fn ask(&mut self, request: &Request) -> Result<Answer, RemoteError> {
        send(&mut self.stream, request)?;
        match receive(&mut self.input)? {
            Answer::Refused(reason) => Err(RemoteError::Refused(reason)),
            answer => Ok(answer),
        }
    }
}

#[derive(Debug)]
pub struct IncomingFile {
    pub size: u64,
    input: FrameReader<Stream>,
    block: Vec<u8>,
    used: usize,
    finished: bool,
}

impl io::Read for IncomingFile {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        while self.used == self.block.len() {
            if self.finished {
                return Ok(0);
            }
            match self.input.read().map_err(io::Error::other)? {
                Parcel::Data(block) => {
                    self.block = block;
                    self.used = 0;
                }
                Parcel::Json(text) => match serde_json::from_slice(&text)? {
                    Answer::FileEnd => self.finished = true,
                    Answer::Refused(reason) => return Err(io::Error::other(reason)),
                    _ => return Err(io::ErrorKind::InvalidData.into()),
                },
            }
        }
        let count = buffer.len().min(self.block.len() - self.used);
        buffer[..count].copy_from_slice(&self.block[self.used..self.used + count]);
        self.used += count;
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::session::SessionDirectory;
    use crate::session::size::Profile;

    #[test]
    fn a_burn_is_answered_before_the_session_ends() {
        let directory = SessionDirectory::create().unwrap();
        let shared = Shared::new(State::new("test".to_owned(), Profile::Lite, None));
        let (events, orders) = sync_channel(1);
        let _server = Server::start(&directory.remote(), shared, events).unwrap();
        for _ in 0..50 {
            let mut client = Stream::connect(directory.remote()).unwrap();
            send(&mut client, &Request::Burn).unwrap();
            let Ok(Event::Order(Order::Burn { done })) = orders.recv_timeout(REQUEST_LIMIT) else {
                panic!("the burn did not arrive");
            };
            confirm_burned(done.into_iter());
            client.set_nonblocking(true).unwrap();
            let answer = receive(&mut FrameReader::new(client)).unwrap();
            assert!(matches!(answer, Answer::Done));
        }
    }

    #[test]
    fn a_lost_client_does_not_hold_the_session_open() {
        let (done, wait) = mpsc::channel();
        drop(wait);
        let started = Instant::now();
        confirm_burned([done].into_iter());
        assert!(started.elapsed() < ANSWERED_LIMIT / 2);
    }
}
