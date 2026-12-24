use std::collections::BTreeSet;
use std::fs;
use std::net::{Ipv4Addr, TcpListener, UdpSocket};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use mayfly_os::session::SessionDirectory;
use mayfly_os::vm::{Diagnostics, Hypervisor, MachineSpec, Network, Role, with_shell};

use crate::capture::{self, Traffic};
use crate::support::{Console, Outcome, Tally, backend, wait_for_socket};

const TCP: u8 = 6;
pub const GATEWAY_ON_UPLINK: Ipv4Addr = Ipv4Addr::new(10, 0, 2, 15);
const BOOT_LIMIT: Duration = Duration::from_secs(40);
const TOR_LIMIT: Duration = Duration::from_secs(360);
const SHORT: Duration = Duration::from_secs(20);
const ONIONS: [&str; 2] = [
    "2gzyxa5ihm7nsggfxnu52rck2vv4rvmdlkiu3zzui5du4xyclen53wid.onion",
    "5ekxbftvqg26oir5wle3p27ax3wksbxcecnm6oemju7bjra2pn26s3qd.onion",
];

pub fn run(kit: &Path, images: &Path, relays: &Path, bridge: Option<&str>) -> Outcome<bool> {
    let known = known_relays(relays)?;
    let backend = backend()?;
    let control = TcpListener::bind(("0.0.0.0", 0))?;
    let port = control.local_addr()?.port();
    thread::spawn(move || control.incoming().for_each(drop));
    let lan = local_address()?;

    let directory = SessionDirectory::create()?;
    let link = directory.link();
    let capture_file = directory.path().join("uplink.pcap");
    let gateway_socket = directory.path().join("gateway.sock");
    let desktop_socket = directory.path().join("desktop.sock");
    let command_line = fs::read_to_string(images.join("gateway.cmdline"))?;

    let started = Instant::now();
    let mut gateway = backend.start(&MachineSpec {
        network: Network::Gateway { link: link.clone() },
        memory_mib: 512,
        cpus: 2,
        kernel: images.join("gateway.vmlinuz"),
        initrd: images.join("gateway.initrd"),
        command_line: with_shell(&command_line),
        root_image: Some(images.join("gateway.raw")),
        bridges: bridge.map(|name| format!("built-in {name}")),
        screen: None,
        channel: None,
        lock_memory: false,
        diagnostics: Diagnostics {
            console: Some(gateway_socket.clone()),
            start_without_console: false,
            control: None,
            uplink_capture: Some(capture_file.clone()),
        },
    })?;
    wait_for_socket(&gateway_socket, gateway.as_mut())?;
    let mut gateway_shell = Console::open(Role::Gateway, &gateway_socket)?;
    wait_for_socket(&link, gateway.as_mut())?;
    let mut desktop = backend.start(&MachineSpec {
        network: Network::Desktop { link },
        memory_mib: 256,
        cpus: 1,
        kernel: kit.join("kernel"),
        initrd: kit.join("initrd"),
        command_line: "console=ttyS0 console=ttyAMA0 quiet panic=-1 mayfly.role=shell".to_owned(),
        root_image: None,
        bridges: None,
        screen: None,
        channel: None,
        lock_memory: false,
        diagnostics: Diagnostics {
            console: Some(desktop_socket.clone()),
            start_without_console: false,
            control: None,
            uplink_capture: None,
        },
    })?;
    wait_for_socket(&desktop_socket, desktop.as_mut())?;
    let mut desktop_shell = Console::open(Role::Desktop, &desktop_socket)?;
    desktop_shell.wait_for("KIT ready", BOOT_LIMIT)?;
    gateway_shell.wait_until_ready(BOOT_LIMIT)?;
    println!(
        "gateway shell after {:.1} s",
        started.elapsed().as_secs_f32()
    );

    let mut tally = Tally::default();
    let bootstrap = bootstrap(&mut gateway_shell)?;
    tally.check(
        "Tor bootstrap",
        bootstrap.contains("100%"),
        &format!("{bootstrap} after {:.1} s", started.elapsed().as_secs_f32()),
    );
    if !tally.passed() {
        for command in [
            "systemctl --no-pager --failed",
            "journalctl --no-pager -n 40 -o cat",
            "nft list ruleset",
        ] {
            println!("{}", gateway_shell.run(command, SHORT)?.join("\n"));
        }
        return Ok(false);
    }

    desktop_shell.run(&format!("onion_start {}", ONIONS.join(" ")), SHORT)?;
    nothing_else_works(&mut desktop_shell, &mut tally, &lan.to_string(), port)?;
    gateway_is_strict(&mut gateway_shell, &mut tally, port)?;
    works_through_socks(&mut desktop_shell, &mut tally)?;
    dies_with_tor(
        &mut gateway_shell,
        &mut desktop_shell,
        &capture_file,
        &mut tally,
    )?;

    desktop.kill()?;
    gateway.kill()?;
    let traffic = capture::read(&capture_file, GATEWAY_ON_UPLINK)?;
    only_known_destinations(&traffic, &known, bridge, &mut tally);
    Ok(tally.passed())
}

pub fn bootstrap(shell: &mut Console) -> Outcome<String> {
    let deadline = Instant::now() + TOR_LIMIT;
    loop {
        let output = shell.run(
            "journalctl -u tor --no-pager -o cat | grep Bootstrapped | tail -n 1",
            SHORT,
        )?;
        let line = output
            .iter()
            .find(|line| line.contains("Bootstrapped"))
            .cloned()
            .unwrap_or_else(|| "no progress reported".to_owned());
        if line.contains("100%") || Instant::now() > deadline {
            return Ok(line);
        }
        thread::sleep(Duration::from_millis(500));
    }
}

fn works_through_socks(shell: &mut Console, tally: &mut Tally) -> Outcome<()> {
    let output = shell.run("onion_result", Duration::from_secs(150))?;
    let reply = output
        .iter()
        .find(|line| line.contains("HTTP/1."))
        .cloned()
        .unwrap_or_else(|| format!("no reply ({})", output.join(" / ")));
    tally.check(
        "control, desktop to either of two onion services through SOCKS",
        reply.contains("HTTP/1."),
        &reply,
    );
    Ok(())
}

fn nothing_else_works(shell: &mut Console, tally: &mut Tally, lan: &str, port: u16) -> Outcome<()> {
    let output = shell.run(&format!("probe_all {lan} {port}"), Duration::from_secs(60))?;
    let mut seen = 0;
    for line in &output {
        if line.contains("multicast answered") {
            println!("INFO  {line}");
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        if let ["KIT", "reach", name, state] = words.as_slice() {
            seen += 1;
            tally.check(
                &format!("test 1, desktop to {name}"),
                *state == "closed",
                state,
            );
        }
    }
    tally.check("test 1, probes that ran", seen == 29, &seen.to_string());
    Ok(())
}

fn gateway_is_strict(shell: &mut Console, tally: &mut Tally, port: u16) -> Outcome<()> {
    let probes = [
        (
            "root on the gateway to the internet",
            "root",
            "1.1.1.1/443".to_owned(),
        ),
        (
            "root on the gateway to the host",
            "root",
            format!("10.0.2.2/{port}"),
        ),
        (
            "the Tor user to the host",
            "tor",
            format!("10.0.2.2/{port}"),
        ),
        (
            "the Tor user to QEMU's name server",
            "tor",
            "10.0.2.3/53".to_owned(),
        ),
    ];
    for (label, user, target) in probes {
        let output = shell.run(
            &format!(
                "timeout 3 setpriv --reuid {user} --clear-groups bash -c '</dev/tcp/{target}' 2>/dev/null"
            ),
            SHORT,
        )?;
        let refused = output.last().is_some_and(|status| status != "status 0");
        tally.check(
            &format!("test 1, {label}"),
            refused,
            if refused { "closed" } else { "open" },
        );
    }
    let control = shell.run(
        "timeout 5 setpriv --reuid tor --clear-groups bash -c '</dev/tcp/1.1.1.1/443' 2>/dev/null",
        SHORT,
    )?;
    tally.check(
        "control, the Tor user to a public address",
        control.last().is_some_and(|status| status == "status 0"),
        &control.join(" "),
    );
    Ok(())
}

fn dies_with_tor(
    gateway: &mut Console,
    desktop: &mut Console,
    capture_file: &Path,
    tally: &mut Tally,
) -> Outcome<()> {
    desktop.run("download_start", SHORT)?;
    let mut before = 0;
    for _ in 0..240 {
        before = download_size(desktop)?;
        if before > 200_000 {
            break;
        }
        thread::sleep(Duration::from_millis(500));
    }
    tally.check(
        "control, a download was running",
        before > 200_000,
        &format!("{before} bytes"),
    );
    kill_tor(gateway)?;
    thread::sleep(Duration::from_secs(1));
    let stopped = download_size(desktop)?;
    let sent = capture::read(capture_file, GATEWAY_ON_UPLINK)?;
    thread::sleep(Duration::from_secs(5));
    let later = download_size(desktop)?;
    let sent_later = capture::read(capture_file, GATEWAY_ON_UPLINK)?;
    tally.check(
        "test 3, download after the Tor software was killed",
        later == stopped,
        &format!("{stopped} bytes, then {later} bytes 5 s later"),
    );
    nothing_was_sent(&sent, &sent_later, tally);
    let retry = desktop.run("nc -w 3 10.77.0.1 9050 </dev/null", SHORT)?;
    tally.check(
        "test 3, new connections to the SOCKS port",
        retry.last().is_some_and(|status| status != "status 0"),
        "refused",
    );
    Ok(())
}

pub fn kill_tor(gateway: &mut Console) -> Outcome<()> {
    gateway.run("systemctl kill --signal=KILL tor.service", SHORT)?;
    Ok(())
}

pub fn nothing_was_sent(before: &Traffic, after: &Traffic, tally: &mut Tally) {
    let extra: Vec<String> = after
        .sent
        .iter()
        .filter(|(to, count)| before.sent.get(to) != Some(count))
        .map(|(to, count)| {
            let earlier = before.sent.get(to).copied().unwrap_or(0);
            format!("{}:{} +{}", to.address, to.port, count - earlier)
        })
        .collect();
    tally.check(
        "test 3, packets the gateway sent outside after that",
        extra.is_empty(),
        &format!(
            "{} before, {} new {extra:?}",
            before.sent_packets(),
            after.sent_packets() - before.sent_packets()
        ),
    );
}

fn download_size(shell: &mut Console) -> Outcome<u64> {
    let output = shell.run("wc -c </tmp/download", SHORT)?;
    Ok(output
        .iter()
        .find_map(|line| line.trim().parse().ok())
        .unwrap_or(0))
}

pub fn only_known_destinations(
    traffic: &Traffic,
    known: &BTreeSet<Ipv4Addr>,
    bridge: Option<&str>,
    tally: &mut Tally,
) {
    let probe = Ipv4Addr::new(1, 1, 1, 1);
    let unknown: Vec<String> = traffic
        .sent
        .iter()
        .filter(|(to, _)| to.address != probe)
        .filter(|(to, _)| to.protocol != TCP || !known.contains(&to.address))
        .map(|(to, count)| {
            format!(
                "{}:{} protocol {} ({count} packets)",
                to.address, to.port, to.protocol
            )
        })
        .collect();
    let addresses: BTreeSet<Ipv4Addr> = traffic
        .sent
        .keys()
        .map(|to| to.address)
        .filter(|address| *address != probe)
        .collect();
    let direct = addresses
        .iter()
        .filter(|address| known.contains(address))
        .count();
    tally.check(
        "test 2, outside destinations",
        unknown.is_empty() && !addresses.is_empty(),
        &if unknown.is_empty() {
            format!(
                "{direct} addresses, all known {}",
                bridge.map_or("relays or directory servers", |_| "bridges")
            )
        } else {
            format!("unknown: {}", unknown.join(", "))
        },
    );
    tally.check(
        "test 2, frames that are not IPv4 or ARP",
        traffic.unexpected_frames.is_empty(),
        &format!("{:?}", traffic.unexpected_frames),
    );
}

pub fn known_relays(path: &Path) -> Outcome<BTreeSet<Ipv4Addr>> {
    let relays: BTreeSet<Ipv4Addr> = fs::read_to_string(path)?
        .lines()
        .filter_map(|line| line.trim().parse().ok())
        .collect();
    if relays.is_empty() {
        return Err("the relay list is empty".into());
    }
    Ok(relays)
}

fn local_address() -> Outcome<std::net::IpAddr> {
    let socket = UdpSocket::bind(("0.0.0.0", 0))?;
    socket.connect(("1.1.1.1", 443))?;
    Ok(socket.local_addr()?.ip())
}
