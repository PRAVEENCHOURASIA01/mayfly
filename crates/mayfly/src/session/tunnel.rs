use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, sync_channel};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use smoltcp::iface::{Config, Interface, SocketHandle, SocketSet};
use smoltcp::phy::{Device, DeviceCapabilities, Medium, RxToken, TxToken};
use smoltcp::socket::tcp;
use smoltcp::time::Instant;
use smoltcp::wire::{EthernetAddress, IpAddress, IpCidr};

use super::socket::{Listener, Stream};

const OWN_CARD: [u8; 6] = [0x52, 0x54, 0x00, 0x6d, 0x66, 0x02];
const OWN_ADDRESS: IpAddress = IpAddress::v4(10, 77, 0, 2);
const GATEWAY: IpAddress = IpAddress::v4(10, 77, 0, 1);
const PORT: u16 = 9053;
const FIRST_LOCAL_PORT: u16 = 49152;
const LONGEST_FRAME: usize = 1514;
const WAITING_FRAMES: usize = 512;
const WINDOW: usize = 256 * 1024;
const MOST_CLIENTS: usize = 8;
const PAUSE: Duration = Duration::from_millis(2);
const SEND_LIMIT: Duration = Duration::from_secs(5);

#[derive(Debug)]
pub struct Tunnel {
    path: PathBuf,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Tunnel {
    pub fn open(link: &Path, path: PathBuf) -> io::Result<Self> {
        let wire = Wire::connect(link)?;
        let listener = Listener::bind(&path)?;
        listener.set_nonblocking(true)?;
        let mut seed = [0; 10];
        getrandom::fill(&mut seed).map_err(io::Error::other)?;
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);
        let worker = thread::spawn(move || {
            if let Err(error) = Relay::new(wire, listener, seed).run(&stopped) {
                eprintln!("mayfly: the link to the gateway closed: {error}");
            }
        });
        Ok(Tunnel {
            path,
            stop,
            worker: Some(worker),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for Tunnel {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take()
            && worker.join().is_err()
        {
            eprintln!("mayfly: the relay to the gateway stopped unexpectedly");
        }
    }
}

struct Wire {
    output: Stream,
    frames: Receiver<Vec<u8>>,
    next: Option<Vec<u8>>,
    failure: Option<io::Error>,
}

impl Wire {
    fn connect(link: &Path) -> io::Result<Self> {
        let output = Stream::connect(link)?;
        output.set_write_timeout(Some(SEND_LIMIT))?;
        let mut input = output.try_clone()?;
        let (sender, frames) = sync_channel(WAITING_FRAMES);
        thread::spawn(move || {
            while let Ok(frame) = read_frame(&mut input) {
                if sender.send(frame).is_err() {
                    return;
                }
            }
        });
        Ok(Wire {
            output,
            frames,
            next: None,
            failure: None,
        })
    }

    fn wait(&mut self, limit: Duration) -> io::Result<()> {
        if self.next.is_none() {
            match self.frames.recv_timeout(limit) {
                Ok(frame) => self.next = Some(frame),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
            }
        }
        self.failure.take().map_or(Ok(()), Err)
    }

    fn send(&mut self, frame: &[u8]) {
        let sent = u32::try_from(frame.len())
            .map_err(io::Error::other)
            .and_then(|length| {
                let mut message = Vec::with_capacity(4 + frame.len());
                message.extend(length.to_be_bytes());
                message.extend(frame);
                self.output.write_all(&message)
            });
        if let Err(error) = sent {
            self.failure = Some(error);
        }
    }
}

fn read_frame(input: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut length = [0; 4];
    input.read_exact(&mut length)?;
    let length = u32::from_be_bytes(length) as usize;
    if length > LONGEST_FRAME {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut frame = vec![0; length];
    input.read_exact(&mut frame)?;
    Ok(frame)
}

struct Received(Vec<u8>);

impl RxToken for Received {
    fn consume<R, F: FnOnce(&[u8]) -> R>(self, read: F) -> R {
        read(&self.0)
    }
}

struct Outgoing<'a>(&'a mut Wire);

impl TxToken for Outgoing<'_> {
    fn consume<R, F: FnOnce(&mut [u8]) -> R>(self, length: usize, fill: F) -> R {
        let mut frame = vec![0; length];
        let result = fill(&mut frame);
        self.0.send(&frame);
        result
    }
}

impl Device for Wire {
    type RxToken<'a> = Received;
    type TxToken<'a> = Outgoing<'a>;

    fn receive(&mut self, _: Instant) -> Option<(Received, Outgoing<'_>)> {
        let frame = self.next.take().or_else(|| self.frames.try_recv().ok())?;
        Some((Received(frame), Outgoing(self)))
    }

    fn transmit(&mut self, _: Instant) -> Option<Outgoing<'_>> {
        Some(Outgoing(self))
    }

    fn capabilities(&self) -> DeviceCapabilities {
        let mut capabilities = DeviceCapabilities::default();
        capabilities.medium = Medium::Ethernet;
        capabilities.max_transmission_unit = LONGEST_FRAME;
        capabilities
    }
}

struct Client {
    stream: Stream,
    handle: SocketHandle,
    finished_sending: bool,
    finished_receiving: bool,
}

struct Relay {
    wire: Wire,
    listener: Listener,
    network: Interface,
    sockets: SocketSet<'static>,
    clients: Vec<Client>,
    next_port: u16,
    block: Vec<u8>,
}

impl Relay {
    fn new(mut wire: Wire, listener: Listener, seed: [u8; 10]) -> Self {
        let [port @ .., _, _, _, _, _, _, _, _] = seed;
        let [_, _, random @ ..] = seed;
        let mut config = Config::new(EthernetAddress(OWN_CARD).into());
        config.random_seed = u64::from_be_bytes(random);
        let mut network = Interface::new(config, &mut wire, Instant::now());
        network.update_ip_addrs(|addresses| {
            addresses.push(IpCidr::new(OWN_ADDRESS, 30)).ok();
        });
        Relay {
            wire,
            listener,
            network,
            sockets: SocketSet::new(Vec::new()),
            clients: Vec::new(),
            next_port: FIRST_LOCAL_PORT + u16::from_be_bytes(port) % 8192,
            block: vec![0; 32 * 1024],
        }
    }

    fn run(mut self, stop: &AtomicBool) -> io::Result<()> {
        while !stop.load(Ordering::Acquire) {
            self.welcome()?;
            self.network
                .poll(Instant::now(), &mut self.wire, &mut self.sockets);
            let mut moved = false;
            for client in &mut self.clients {
                let socket = self.sockets.get_mut::<tcp::Socket>(client.handle);
                moved |= client.exchange(socket, &mut self.block);
            }
            self.forget_finished();
            self.wire.wait(if moved { Duration::ZERO } else { PAUSE })?;
        }
        Ok(())
    }

    fn welcome(&mut self) -> io::Result<()> {
        while self.clients.len() < MOST_CLIENTS {
            let Ok((stream, _)) = self.listener.accept() else {
                return Ok(());
            };
            stream.set_nonblocking(true)?;
            let buffer = || tcp::SocketBuffer::new(vec![0; WINDOW]);
            let mut socket = tcp::Socket::new(buffer(), buffer());
            socket.set_nagle_enabled(false);
            socket
                .connect(self.network.context(), (GATEWAY, PORT), self.next_port)
                .map_err(|error| io::Error::other(error.to_string()))?;
            self.next_port = self.next_port.checked_add(1).unwrap_or(FIRST_LOCAL_PORT);
            self.clients.push(Client {
                stream,
                handle: self.sockets.add(socket),
                finished_sending: false,
                finished_receiving: false,
            });
        }
        Ok(())
    }

    fn forget_finished(&mut self) {
        let sockets = &mut self.sockets;
        self.clients.retain(|client| {
            let socket = sockets.get_mut::<tcp::Socket>(client.handle);
            let over = matches!(socket.state(), tcp::State::Closed | tcp::State::TimeWait)
                || (client.finished_receiving && client.finished_sending);
            if over && socket.recv_queue() == 0 {
                client.stream.shutdown(Shutdown::Both).ok();
                sockets.remove(client.handle);
                return false;
            }
            true
        });
    }
}

impl Client {
    fn exchange(&mut self, socket: &mut tcp::Socket, block: &mut [u8]) -> bool {
        self.send(socket, block) | self.receive(socket)
    }

    fn send(&mut self, socket: &mut tcp::Socket, block: &mut [u8]) -> bool {
        let room = (socket.send_capacity() - socket.send_queue()).min(block.len());
        if self.finished_sending || !socket.may_send() || room == 0 {
            return false;
        }
        match self.stream.read(&mut block[..room]) {
            Ok(0) => {
                self.finished_sending = true;
                socket.close();
                true
            }
            Ok(count) => socket.send_slice(&block[..count]).is_ok(),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => false,
            Err(_) => {
                self.finished_sending = true;
                self.finished_receiving = true;
                socket.abort();
                true
            }
        }
    }

    fn receive(&mut self, socket: &mut tcp::Socket) -> bool {
        if self.finished_receiving {
            return false;
        }
        if !socket.can_recv() {
            let closed_by_gateway = !socket.may_recv()
                && !matches!(
                    socket.state(),
                    tcp::State::SynSent | tcp::State::SynReceived
                );
            if closed_by_gateway {
                self.finished_receiving = true;
                self.stream.shutdown(Shutdown::Write).ok();
            }
            return false;
        }
        let stream = &mut self.stream;
        let outcome = socket.recv(|data| match stream.write(data) {
            Ok(count) => (count, Ok(count > 0)),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => (0, Ok(false)),
            Err(error) => (data.len(), Err(error)),
        });
        match outcome {
            Ok(Ok(moved)) => moved,
            Ok(Err(_)) | Err(_) => {
                self.finished_receiving = true;
                self.finished_sending = true;
                socket.abort();
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_longer_than_ethernet_allows_are_refused() {
        let mut long = Vec::from(1515u32.to_be_bytes());
        long.extend([0; 1515]);
        assert!(read_frame(&mut long.as_slice()).is_err());
        let short = [0, 0, 0, 2, 7, 8];
        assert_eq!(read_frame(&mut short.as_slice()).unwrap(), [7, 8]);
        assert!(read_frame(&mut [0, 0, 0, 2, 7].as_slice()).is_err());
    }
}
