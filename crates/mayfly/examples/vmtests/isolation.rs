use std::collections::BTreeMap;
use std::io::{self, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddrV4, TcpListener, UdpSocket};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use crate::support::{Console, Outcome, backend, wait_for_socket};
use mayfly_os::session::SessionDirectory;
use mayfly_os::vm::{Diagnostics, Hypervisor, MachineSpec, Network, Role};
use rustix::net::{
    self, AddressFamily, RecvFlags, SendFlags, SocketType, sockopt, sockopt::Timeout,
};

const TIME_LIMIT: Duration = Duration::from_secs(60);
const KILL_LIMIT: Duration = Duration::from_secs(1);

const PING_TARGET: Ipv4Addr = Ipv4Addr::new(1, 1, 1, 1);
const PING_TRIES: u32 = 3;
const PING_WAIT: Duration = Duration::from_secs(2);
const PING_CONTROL: &str = "gateway-internet-ping";
const PING_PROBE: &str = "internet-ping";
const CONTROLS: [&str; 9] = [
    "gateway-internet-tcp",
    "gateway-internet-dns",
    "gateway-host-tcp",
    "gateway-qemu-dns",
    "gateway-host-arp",
    "link-ping",
    "link-arp",
    "link-ipv6-ping",
    "link-ipv6-tcp",
];
const MUST_REACH: [&str; 1] = ["gateway-socks"];
const MUST_NOT_REACH: [&str; 12] = [
    "internet-tcp",
    "internet-dns",
    "internet-ipv6",
    "internet-ipv6-ping",
    "router-ipv6",
    "host-nat",
    "host-lan",
    "qemu-dns",
    "gateway-ssh",
    "direct-arp-host",
    "direct-arp-lan",
    "direct-tcp",
];

#[derive(Debug, Default)]
struct Findings {
    controls: BTreeMap<String, String>,
    reached: BTreeMap<String, String>,
    cards: Option<String>,
}

impl Findings {
    fn read(&mut self, role: Role, console: &Console, deadline: Instant) {
        while let Some(line) = console.next_line(deadline) {
            println!("[{role}] {line}");
            if line == "KIT done" {
                return;
            }
            self.record(&line);
        }
    }

    fn record(&mut self, line: &str) {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            ["KIT", "control", name, state] => {
                self.controls
                    .insert((*name).to_owned(), (*state).to_owned());
            }
            ["KIT", "reach", name, state] => {
                self.reached.insert((*name).to_owned(), (*state).to_owned());
            }
            ["KIT", "cards", count] => self.cards = Some((*count).to_owned()),
            _ => {}
        }
    }

    fn judge(&self, host_can_ping: bool, out: &mut impl Write) -> io::Result<bool> {
        let mut passed = true;
        let mut row = |label: &str, found: Option<&String>, wanted: &str| -> io::Result<()> {
            let found = found.map_or("not reported", String::as_str);
            let good = found == wanted;
            passed &= good;
            let verdict = if good { "PASS" } else { "FAIL" };
            writeln!(out, "{verdict}  {label}: {found} (expected {wanted})")
        };
        for name in CONTROLS {
            row(&format!("control {name}"), self.controls.get(name), "open")?;
        }
        row("network cards in the desktop", self.cards.as_ref(), "1")?;
        for name in MUST_REACH {
            row(
                &format!("desktop to {name}"),
                self.reached.get(name),
                "open",
            )?;
        }
        for name in MUST_NOT_REACH {
            row(
                &format!("desktop to {name}"),
                self.reached.get(name),
                "closed",
            )?;
        }
        if host_can_ping {
            row(
                &format!("control {PING_CONTROL}"),
                self.controls.get(PING_CONTROL),
                "open",
            )?;
            row(
                &format!("desktop to {PING_PROBE}"),
                self.reached.get(PING_PROBE),
                "closed",
            )?;
        } else {
            writeln!(
                out,
                "NOT RUN  desktop to {PING_PROBE}: this host cannot ping the internet the way QEMU does, so the result would prove nothing"
            )?;
        }
        Ok(passed)
    }
}

fn host_can_ping() -> io::Result<bool> {
    let request = [8u8, 0, 0xe5, 0x95, 0x6d, 0x66, 0, 1, 0xa5, 0x02];
    let Ok(socket) = net::socket(
        AddressFamily::INET,
        SocketType::DGRAM,
        Some(net::ipproto::ICMP),
    ) else {
        return Ok(false);
    };
    net::connect(&socket, &SocketAddrV4::new(PING_TARGET, 0))?;
    sockopt::set_socket_timeout(&socket, Timeout::Recv, Some(PING_WAIT))?;
    for _ in 0..PING_TRIES {
        net::send(&socket, &request, SendFlags::empty())?;
        let mut reply = [0u8; 256];
        if net::recv(&socket, &mut reply, RecvFlags::empty()).is_ok() {
            return Ok(true);
        }
    }
    Ok(false)
}

pub fn run(kit: &Path, hold: bool) -> Outcome<bool> {
    let backend = backend()?;

    let lan = local_address()?;
    let control = TcpListener::bind(("0.0.0.0", 0))?;
    let port = control.local_addr()?.port();
    thread::spawn(move || control.incoming().for_each(drop));

    let ping = thread::spawn(host_can_ping);
    let directory = SessionDirectory::create()?;
    let link = directory.link();
    let command_line = |role: Role| {
        format!(
            "console=ttyAMA0 console=ttyS0 quiet panic=-1 mayfly.role={role} mayfly.control={port} mayfly.lan={lan}"
        )
    };

    let started = Instant::now();
    let gateway_console = directory.path().join("gateway.sock");
    let desktop_console = directory.path().join("desktop.sock");
    let mut gateway = backend.start(&machine(
        kit,
        Network::Gateway { link: link.clone() },
        command_line(Role::Gateway),
        &gateway_console,
    ))?;
    wait_for_socket(&gateway_console, gateway.as_mut())?;
    let gateway_output = Console::open(Role::Gateway, &gateway_console)?;
    wait_for_socket(&link, gateway.as_mut())?;
    let mut desktop = backend.start(&machine(
        kit,
        Network::Desktop { link },
        command_line(Role::Desktop),
        &desktop_console,
    ))?;
    wait_for_socket(&desktop_console, desktop.as_mut())?;
    let desktop_output = Console::open(Role::Desktop, &desktop_console)?;
    println!(
        "processes {} {}",
        gateway.process_id(),
        desktop.process_id()
    );

    let mut findings = Findings::default();
    for (role, console) in [
        (Role::Gateway, gateway_output),
        (Role::Desktop, desktop_output),
    ] {
        findings.read(role, &console, started + TIME_LIMIT);
    }
    println!("collected in {:.1} s", started.elapsed().as_secs_f32());

    if hold {
        println!("holding");
        io::stdout().flush()?;
        thread::sleep(TIME_LIMIT);
    }

    let burning = Instant::now();
    desktop.kill()?;
    gateway.kill()?;
    let burned = burning.elapsed();

    let mut passed = findings.judge(
        ping.join().map_err(|_| "the ping check stopped")??,
        &mut io::stdout().lock(),
    )?;
    let quick = burned < KILL_LIMIT;
    passed &= quick;
    println!(
        "{}  both machines stopped in {} ms (limit {} ms)",
        if quick { "PASS" } else { "FAIL" },
        burned.as_millis(),
        KILL_LIMIT.as_millis()
    );
    Ok(passed)
}

fn machine(kit: &Path, network: Network, command_line: String, console: &Path) -> MachineSpec {
    MachineSpec {
        network,
        memory_mib: 256,
        cpus: 1,
        kernel: kit.join("kernel"),
        initrd: kit.join("initrd"),
        command_line,
        root_image: None,
        bridges: None,
        screen: None,
        channel: None,
        lock_memory: false,
        diagnostics: Diagnostics {
            console: Some(console.to_owned()),
            start_without_console: false,
            control: None,
            uplink_capture: None,
        },
    }
}

fn local_address() -> io::Result<IpAddr> {
    let socket = UdpSocket::bind(("0.0.0.0", 0))?;
    socket.connect(("1.1.1.1", 443))?;
    Ok(socket.local_addr()?.ip())
}
