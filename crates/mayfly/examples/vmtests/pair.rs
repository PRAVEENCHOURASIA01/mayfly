use std::fs;
use std::net::{TcpListener, UdpSocket};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use mayfly_os::session::SessionDirectory;
use mayfly_os::vm::{Diagnostics, Hypervisor, Machine, MachineSpec, Network, Role, Screen, Window};

use crate::control::Control;
use crate::support::{Console, Outcome, backend, wait_for_socket, with_shell};

const BOOT_LIMIT: Duration = Duration::from_secs(40);
pub const SCREEN: Screen = Screen {
    width: 1440,
    height: 900,
    window: Window::Hidden,
};

#[derive(Debug)]
pub struct Pair {
    pub desktop: Box<dyn Machine>,
    pub gateway: Box<dyn Machine>,
    pub desktop_shell: Console,
    pub gateway_shell: Console,
    pub control: Control,
    pub capture: PathBuf,
    pub lan: String,
    pub port: u16,
    pub started: Instant,
    _directory: SessionDirectory,
}

impl Pair {
    pub fn start(images: &Path, desktop_memory: u32) -> Outcome<Self> {
        let backend = backend()?;
        let listener = TcpListener::bind(("0.0.0.0", 0))?;
        let port = listener.local_addr()?.port();
        thread::spawn(move || listener.incoming().for_each(drop));

        let directory = SessionDirectory::create()?;
        let link = directory.link();
        let capture = directory.path().join("uplink.pcap");
        let socket = |name: &str| directory.path().join(name);
        let started = Instant::now();

        let gateway_console = socket("gateway.sock");
        let mut gateway = backend.start(&machine(
            images,
            Network::Gateway { link: link.clone() },
            512,
            Diagnostics {
                console: Some(gateway_console.clone()),
                control: None,
                uplink_capture: Some(capture.clone()),
            },
        )?)?;
        wait_for_socket(&gateway_console, gateway.as_mut())?;
        let gateway_shell = Console::open(Role::Gateway, &gateway_console)?;
        wait_for_socket(&link, gateway.as_mut())?;

        let desktop_console = socket("desktop.sock");
        let desktop_control = socket("control.sock");
        let mut desktop = backend.start(&machine(
            images,
            Network::Desktop { link },
            desktop_memory,
            Diagnostics {
                console: Some(desktop_console.clone()),
                control: Some(desktop_control.clone()),
                uplink_capture: None,
            },
        )?)?;
        wait_for_socket(&desktop_console, desktop.as_mut())?;
        let desktop_shell = Console::open(Role::Desktop, &desktop_console)?;
        wait_for_socket(&desktop_control, desktop.as_mut())?;
        let control = Control::open(&desktop_control)?;

        Ok(Pair {
            desktop,
            gateway,
            desktop_shell,
            gateway_shell,
            control,
            capture,
            lan: local_address()?,
            port,
            started,
            _directory: directory,
        })
    }

    pub fn wait_until_ready(&mut self) -> Outcome<()> {
        self.desktop_shell.wait_until_ready(BOOT_LIMIT)?;
        self.gateway_shell.wait_until_ready(BOOT_LIMIT)
    }

    pub fn kill(&mut self) -> Outcome<Duration> {
        let started = Instant::now();
        self.desktop.kill()?;
        self.gateway.kill()?;
        Ok(started.elapsed())
    }
}

fn machine(
    images: &Path,
    network: Network,
    memory_mib: u32,
    diagnostics: Diagnostics,
) -> Outcome<MachineSpec> {
    let role = network.role();
    let command_line = fs::read_to_string(images.join(format!("{role}.cmdline")))?;
    Ok(MachineSpec {
        network,
        memory_mib,
        cpus: if role == Role::Desktop { 4 } else { 2 },
        kernel: images.join(format!("{role}.vmlinuz")),
        initrd: images.join(format!("{role}.initrd")),
        command_line: with_shell(&command_line),
        root_image: Some(images.join(format!("{role}.raw"))),
        bridges: None,
        screen: (role == Role::Desktop).then_some(SCREEN),
        diagnostics,
    })
}

fn local_address() -> Outcome<String> {
    let socket = UdpSocket::bind(("0.0.0.0", 0))?;
    socket.connect(("1.1.1.1", 443))?;
    Ok(socket.local_addr()?.ip().to_string())
}
