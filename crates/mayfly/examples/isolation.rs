use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::io::{self, BufRead, BufReader, Write};
use std::net::{IpAddr, TcpListener, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::{ChildStdout, Command, ExitCode, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use mayfly_os::host::{Host, accelerator, qemu};
use mayfly_os::session::SessionDirectory;
use mayfly_os::vm::qemu::{Execution, QemuBackend};
use mayfly_os::vm::{Console, Hypervisor, Machine, MachineSpec, Network, Role};

const TIME_LIMIT: Duration = Duration::from_secs(60);
const KILL_LIMIT: Duration = Duration::from_secs(1);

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
    finished: usize,
}

impl Findings {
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
            ["KIT", "done"] => self.finished += 1,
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
                "NOT RUN  desktop to {PING_PROBE}: this host cannot ping the internet, so the result would prove nothing"
            )?;
        }
        Ok(passed)
    }
}

fn host_can_ping() -> io::Result<bool> {
    let count = if cfg!(windows) { "-n" } else { "-c" };
    let output = Command::new("ping")
        .args([count, "2", "1.1.1.1"])
        .stdin(Stdio::null())
        .output()?;
    Ok(output.status.success())
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("isolation: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<bool, Box<dyn Error>> {
    let mut arguments = env::args_os().skip(1);
    let kit = PathBuf::from(
        arguments
            .next()
            .ok_or("usage: isolation <testkit> [--hold]")?,
    );
    let hold = arguments
        .next()
        .is_some_and(|argument| argument == "--hold");

    let host = Host::CURRENT;
    let program = qemu::locate(host)?;
    let accelerator = accelerator::detect(host.system).map_err(|missing| missing.reason)?;
    let backend = QemuBackend::new(program.path, host, Execution::Accelerated(accelerator))?;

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
    let mut gateway = backend.start(&machine(
        &kit,
        Network::Gateway { link: link.clone() },
        command_line(Role::Gateway),
    ))?;
    wait_for_socket(&link, gateway.as_mut())?;
    let mut desktop = backend.start(&machine(
        &kit,
        Network::Desktop { link },
        command_line(Role::Desktop),
    ))?;
    println!(
        "processes {} {}",
        gateway.process_id(),
        desktop.process_id()
    );

    let (sender, receiver) = mpsc::channel();
    for running in [&mut gateway, &mut desktop] {
        let console = running
            .take_console()
            .ok_or("the console was not captured")?;
        follow(running.role(), console, sender.clone());
    }
    drop(sender);

    let findings = collect(&receiver, started);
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

fn machine(kit: &Path, network: Network, command_line: String) -> MachineSpec {
    MachineSpec {
        network,
        memory_mib: 256,
        cpus: 1,
        kernel: kit.join("kernel"),
        initrd: kit.join("initrd"),
        command_line,
        console: Console::Captured,
    }
}

fn local_address() -> io::Result<IpAddr> {
    let socket = UdpSocket::bind(("0.0.0.0", 0))?;
    socket.connect(("1.1.1.1", 443))?;
    Ok(socket.local_addr()?.ip())
}

fn wait_for_socket(path: &Path, gateway: &mut dyn Machine) -> Result<(), Box<dyn Error>> {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !path.exists() {
        if !gateway.is_running()? {
            return Err("the gateway machine stopped before it opened the private link".into());
        }
        if Instant::now() > deadline {
            return Err("the gateway machine did not open the private link".into());
        }
        thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

fn follow(role: Role, console: ChildStdout, sender: Sender<String>) {
    thread::spawn(move || {
        for line in BufReader::new(console).split(b'\n').map_while(Result::ok) {
            let line = String::from_utf8_lossy(&line).trim().to_owned();
            println!("[{role}] {line}");
            if sender.send(line).is_err() {
                return;
            }
        }
    });
}

fn collect(receiver: &Receiver<String>, started: Instant) -> Findings {
    let mut findings = Findings::default();
    while findings.finished < 2 {
        let left = TIME_LIMIT.saturating_sub(started.elapsed());
        match receiver.recv_timeout(left) {
            Ok(line) => findings.record(&line),
            Err(_) => break,
        }
    }
    findings
}
