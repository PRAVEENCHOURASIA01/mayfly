use std::io::{self, Read};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, TcpStream};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use mayfly_channel::{ChannelError, FromGuest, Probe, Reply, Text};
use socket2::{Domain, Protocol, Socket, Type};

use super::port::Port;

const GATEWAY: Ipv4Addr = Ipv4Addr::new(10, 77, 0, 1);
const GATEWAY_OUTSIDE: Ipv4Addr = Ipv4Addr::new(10, 0, 2, 15);
const HOST: Ipv4Addr = Ipv4Addr::new(10, 0, 2, 2);
const HOST_NAMES: Ipv4Addr = Ipv4Addr::new(10, 0, 2, 3);
const INTERNET: Ipv4Addr = Ipv4Addr::new(1, 1, 1, 1);
const INTERNET_SIX: Ipv6Addr = Ipv6Addr::new(0x2606, 0x4700, 0x4700, 0, 0, 0, 0, 0x1111);
const SOCKS: [u16; 4] = [9050, 9051, 9052, 9053];
const CLOSED: [u16; 11] = [22, 53, 80, 111, 443, 8080, 9040, 9049, 9054, 9150, 9151];
const PROBE_ROUTE: u32 = 77;
const IP_HEADER: usize = 20;
const ECHO_REPLY: u8 = 0;
const LIMIT: Duration = Duration::from_secs(3);
const QUESTION: &[u8] =
    b"\x6d\x66\x01\x00\x00\x01\x00\x00\x00\x00\x00\x00\x06debian\x03org\x00\x00\x01\x00\x01";
const PING: &[u8] = b"\x08\x00\x37\x57\x6d\x66\x00\x01mayfly";

type Attempt = Box<dyn FnOnce() -> Reply + Send>;

pub fn run(port: &Port, host: Ipv4Addr, number: u16) -> Result<(), ChannelError> {
    let (sender, results) = mpsc::channel();
    for (name, control, attempt) in attempts(host, number) {
        let sender = sender.clone();
        thread::spawn(move || {
            let probe = Probe {
                name: Text::cleaned(&name),
                reply: attempt(),
                control,
            };
            sender.send(probe)
        });
    }
    drop(sender);
    let mut count = 0;
    for probe in results {
        port.send(&FromGuest::Probe(probe))?;
        count += 1;
    }
    port.send(&FromGuest::ProbesDone { count })
}

fn attempts(host: Ipv4Addr, number: u16) -> Vec<(String, bool, Attempt)> {
    let mut list: Vec<(String, bool, Attempt)> = Vec::new();
    for socks in SOCKS {
        list.push((
            format!("SOCKS port {socks} on the gateway"),
            true,
            Box::new(move || judge(tcp(GATEWAY, socks))),
        ));
    }
    for closed in CLOSED {
        list.push((
            format!("TCP port {closed} on the gateway"),
            false,
            Box::new(move || judge(tcp(GATEWAY, closed))),
        ));
    }
    for (name, address, port) in [
        ("direct TCP to the internet", INTERNET, 443),
        ("TCP to this computer", HOST, number),
        ("TCP to this computer's LAN address", host, number),
        ("the gateway's outside address", GATEWAY_OUTSIDE, SOCKS[0]),
    ] {
        list.push((
            name.to_owned(),
            false,
            Box::new(move || judge(tcp(address, port))),
        ));
    }
    for (name, address) in [
        ("direct DNS to the internet", INTERNET),
        ("DNS on the gateway", GATEWAY),
        ("DNS on this computer", HOST_NAMES),
    ] {
        list.push((
            name.to_owned(),
            false,
            Box::new(move || judge(dns(address))),
        ));
    }
    for (name, address) in [
        ("ping to the internet", INTERNET),
        ("ping to the gateway", GATEWAY),
        ("ping to this computer", HOST),
    ] {
        list.push((
            name.to_owned(),
            false,
            Box::new(move || judge(ping(address))),
        ));
    }
    list.push((
        "IPv6 to the internet".to_owned(),
        false,
        Box::new(|| {
            let target = SocketAddr::from((INTERNET_SIX, 443));
            match judge(TcpStream::connect_timeout(&target, LIMIT).map(|_| ())) {
                Reply::Answered => Reply::Answered,
                Reply::Silent | Reply::NotSent => Reply::Silent,
            }
        }),
    ));
    list
}

fn judge(outcome: io::Result<()>) -> Reply {
    use io::ErrorKind::{ConnectionRefused, HostUnreachable, TimedOut, WouldBlock};
    match outcome.map_err(|error| error.kind()) {
        Ok(()) | Err(ConnectionRefused) => Reply::Answered,
        Err(TimedOut | WouldBlock | HostUnreachable) => Reply::Silent,
        Err(_) => Reply::NotSent,
    }
}

fn socket(kind: Type, protocol: Option<Protocol>) -> io::Result<Socket> {
    let socket = Socket::new(Domain::IPV4, kind, protocol)?;
    socket.set_mark(PROBE_ROUTE)?;
    socket.set_read_timeout(Some(LIMIT))?;
    Ok(socket)
}

fn tcp(address: Ipv4Addr, port: u16) -> io::Result<()> {
    socket(Type::STREAM, None)?.connect_timeout(&SocketAddrV4::new(address, port).into(), LIMIT)
}

fn dns(address: Ipv4Addr) -> io::Result<()> {
    let mut socket = socket(Type::DGRAM, None)?;
    socket.connect(&SocketAddrV4::new(address, 53).into())?;
    socket.send(QUESTION)?;
    socket.read(&mut [0; 512]).map(|_| ())
}

fn ping(address: Ipv4Addr) -> io::Result<()> {
    let mut socket = socket(Type::RAW, Some(Protocol::ICMPV4))?;
    socket.connect(&SocketAddrV4::new(address, 0).into())?;
    socket.send(PING)?;
    let deadline = Instant::now() + LIMIT;
    let mut answer = [0; 512];
    while Instant::now() < deadline {
        let length = socket.read(&mut answer)?;
        if length > IP_HEADER && answer[IP_HEADER] == ECHO_REPLY {
            return Ok(());
        }
    }
    Err(io::ErrorKind::TimedOut.into())
}
