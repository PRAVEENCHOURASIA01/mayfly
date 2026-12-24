use std::path::Path;

use super::{Execution, QemuBackend, secrets};
use crate::host::accelerator::Accelerator;
use crate::host::{Arch, System};
use crate::vm::{MachineSpec, Network, Screen, VmError, Window};

const LINK_MAC_GATEWAY: &str = "52:54:00:6d:66:01";
const LINK_MAC_DESKTOP: &str = "52:54:00:6d:66:02";
const UPLINK_MAC: &str = "52:54:00:6d:66:03";
const UPLINK: &str =
    "user,id=uplink,ipv6=off,net=10.0.2.0/24,host=10.0.2.2,dns=10.0.2.3,dhcpstart=10.0.2.15";

#[derive(Debug, Default)]
struct Arguments(Vec<String>);

impl Arguments {
    fn flag(&mut self, name: &str) {
        self.0.push(name.to_owned());
    }

    fn option(&mut self, name: &str, value: impl Into<String>) {
        self.0.push(name.to_owned());
        self.0.push(value.into());
    }
}

pub fn build(backend: &QemuBackend, spec: &MachineSpec) -> Result<Vec<String>, VmError> {
    let mut arguments = Arguments::default();
    arguments.option("-name", format!("mayfly-{}", spec.network.role()));
    arguments.flag("-no-user-config");
    arguments.flag("-nodefaults");
    arguments.flag("-no-reboot");
    arguments.option("-machine", machine(backend));
    arguments.option("-accel", acceleration(backend.execution));
    arguments.option("-cpu", processor(backend.execution));
    arguments.option("-smp", spec.cpus.to_string());
    arguments.option("-m", format!("{}M", spec.memory_mib));
    arguments.option("-rtc", "base=utc");
    screen(&mut arguments, backend.system, spec.screen);
    arguments.option("-monitor", "none");
    if backend.features.exit_with_parent {
        arguments.option("-run-with", "exit-with-parent=on");
    }
    if spec.lock_memory {
        arguments.option("-overcommit", "mem-lock=on");
    }
    if backend.features.system_call_filter {
        arguments.option(
            "-sandbox",
            "on,obsolete=deny,elevateprivileges=deny,spawn=deny,resourcecontrol=deny",
        );
    }
    arguments.option("-kernel", text(&spec.kernel)?);
    arguments.option("-initrd", text(&spec.initrd)?);
    arguments.option("-append", spec.command_line.clone());
    arguments.option("-device", "virtio-rng-pci");
    if let Some(path) = &spec.root_image {
        root_image(&mut arguments, path)?;
    }
    if spec.bridges.is_some() {
        arguments.option(
            "-fw_cfg",
            format!(
                "name=opt/io.systemd.credentials/mayfly.bridges,file={}",
                text(&secrets::source(spec))?
            ),
        );
    }
    network(&mut arguments, &spec.network)?;
    if let Some(path) = &spec.channel {
        channel(&mut arguments, path)?;
    }
    diagnostics(&mut arguments, spec)?;
    Ok(arguments.0)
}

fn machine(backend: &QemuBackend) -> String {
    let model = match backend.arch {
        Arch::Arm64 => "virt,gic-version=max",
        Arch::X86_64 => "q35,usb=off,smbus=off,sata=off,vmport=off",
    };
    let dumps = if backend.features.memory_dump_control {
        ",dump-guest-core=off"
    } else {
        ""
    };
    format!("{model},mem-merge=off{dumps}")
}

fn acceleration(execution: Execution) -> &'static str {
    match execution {
        Execution::Accelerated(Accelerator::Hvf) => "hvf",
        Execution::Accelerated(Accelerator::Kvm) => "kvm",
        Execution::Accelerated(Accelerator::Whpx) => "whpx",
        Execution::Emulated => "tcg",
    }
}

fn processor(execution: Execution) -> &'static str {
    match execution {
        Execution::Accelerated(_) => "host",
        Execution::Emulated => "max",
    }
}

fn screen(arguments: &mut Arguments, system: System, screen: Option<Screen>) {
    let Some(screen) = screen else {
        arguments.option("-display", "none");
        return;
    };
    let kind = match system {
        System::Macos => "cocoa,show-cursor=on,zoom-to-fit=on",
        System::Linux | System::Windows => {
            "gtk,gl=off,show-menubar=off,window-close=off,zoom-to-fit=on"
        }
    };
    let display = match screen.window {
        Window::Native => kind.to_owned(),
        Window::FullScreen => format!("{kind},full-screen=on"),
        #[cfg(feature = "diagnostics")]
        Window::Hidden => "none".to_owned(),
    };
    arguments.option("-display", display);
    arguments.option(
        "-device",
        format!(
            "virtio-gpu-pci,edid=off,xres={},yres={}",
            screen.width, screen.height
        ),
    );
    arguments.option("-device", "virtio-keyboard-pci");
    arguments.option("-device", "virtio-tablet-pci");
}

fn root_image(arguments: &mut Arguments, path: &Path) -> Result<(), VmError> {
    arguments.option(
        "-blockdev",
        format!(
            "driver=raw,node-name=root,read-only=on,file.driver=file,file.read-only=on,file.locking=off,file.filename={}",
            text(path)?
        ),
    );
    arguments.option("-device", "virtio-blk-pci,drive=root");
    Ok(())
}

fn channel(arguments: &mut Arguments, path: &Path) -> Result<(), VmError> {
    arguments.option(
        "-chardev",
        format!("socket,id=channel,server=off,path={}", text(path)?),
    );
    arguments.option("-device", "virtio-serial-pci");
    arguments.option("-device", "virtserialport,chardev=channel,name=mayfly");
    Ok(())
}

#[cfg(feature = "diagnostics")]
fn diagnostics(arguments: &mut Arguments, spec: &MachineSpec) -> Result<(), VmError> {
    match &spec.diagnostics.console {
        Some(path) => {
            let wait = if spec.diagnostics.start_without_console {
                "off"
            } else {
                "on"
            };
            arguments.option(
                "-chardev",
                format!(
                    "socket,id=console,path={},server=on,wait={wait}",
                    text(path)?
                ),
            );
            arguments.option("-serial", "chardev:console");
        }
        None => arguments.option("-serial", "none"),
    }
    if let Some(path) = &spec.diagnostics.control {
        arguments.option("-qmp", format!("unix:{},server=on,wait=off", text(path)?));
    }
    if let (Network::Gateway { .. }, Some(path)) = (&spec.network, &spec.diagnostics.uplink_capture)
    {
        arguments.option(
            "-object",
            format!(
                "filter-dump,id=capture,netdev=uplink,maxlen=96,file={}",
                text(path)?
            ),
        );
    }
    Ok(())
}

#[cfg(not(feature = "diagnostics"))]
fn diagnostics(arguments: &mut Arguments, _spec: &MachineSpec) -> Result<(), VmError> {
    arguments.option("-serial", "none");
    Ok(())
}

fn network(arguments: &mut Arguments, network: &Network) -> Result<(), VmError> {
    match network {
        Network::Gateway { link } => {
            arguments.option("-netdev", private_link(link, true)?);
            arguments.option("-device", card("link", LINK_MAC_GATEWAY));
            arguments.option("-netdev", UPLINK);
            arguments.option("-device", card("uplink", UPLINK_MAC));
        }
        Network::Desktop { link } => {
            arguments.option("-netdev", private_link(link, false)?);
            arguments.option("-device", card("link", LINK_MAC_DESKTOP));
        }
    }
    Ok(())
}

fn private_link(path: &Path, listens: bool) -> Result<String, VmError> {
    let server = if listens { "on" } else { "off" };
    Ok(format!(
        "stream,id=link,server={server},addr.type=unix,addr.path={}",
        text(path)?
    ))
}

fn card(network: &str, mac: &str) -> String {
    format!("virtio-net-pci,netdev={network},mac={mac},romfile=")
}

fn text(path: &Path) -> Result<&str, VmError> {
    path.to_str()
        .filter(|text| !text.contains(',') && !text.chars().any(char::is_control))
        .ok_or_else(|| VmError::UnsupportedPath(path.to_owned()))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::vm::qemu::Features;

    fn backend(arch: Arch, execution: Execution) -> QemuBackend {
        QemuBackend {
            binary: PathBuf::from("qemu"),
            system: System::Macos,
            arch,
            execution,
            features: Features {
                exit_with_parent: true,
                system_call_filter: true,
                memory_dump_control: true,
            },
        }
    }

    fn spec(network: Network) -> MachineSpec {
        MachineSpec {
            network,
            memory_mib: 512,
            cpus: 1,
            kernel: PathBuf::from("/images/kernel"),
            initrd: PathBuf::from("/images/initrd"),
            command_line: "quiet".to_owned(),
            root_image: Some(PathBuf::from("/images/root")),
            bridges: None,
            screen: None,
            channel: Some(PathBuf::from("/run/channel")),
            lock_memory: false,
            #[cfg(feature = "diagnostics")]
            diagnostics: crate::vm::Diagnostics::default(),
        }
    }

    fn line(network: Network) -> String {
        let backend = backend(Arch::Arm64, Execution::Accelerated(Accelerator::Hvf));
        build(&backend, &spec(network)).unwrap().join(" ")
    }

    fn gateway() -> Network {
        Network::Gateway {
            link: PathBuf::from("/run/link"),
        }
    }

    fn desktop() -> Network {
        Network::Desktop {
            link: PathBuf::from("/run/link"),
        }
    }

    #[test]
    fn desktop_has_exactly_one_card_and_it_is_the_private_link() {
        let line = line(desktop());
        assert_eq!(line.matches("-netdev").count(), 1);
        assert_eq!(line.matches("virtio-net-pci").count(), 1);
        assert!(line.contains("stream,id=link,server=off,addr.type=unix,addr.path=/run/link"));
        assert!(!line.contains("user,"));
    }

    #[test]
    fn only_the_gateway_has_an_uplink_and_it_has_no_ipv6() {
        let line = line(gateway());
        assert_eq!(line.matches("-netdev").count(), 2);
        assert_eq!(line.matches("user,id=uplink,ipv6=off").count(), 1);
        assert!(line.contains("server=on"));
        assert!(!line.contains("hostfwd"));
        assert!(!line.contains("guestfwd"));
        assert!(!line.contains("smb"));
    }

    #[test]
    fn every_machine_carries_the_hardening_options() {
        for line in [line(gateway()), line(desktop())] {
            for required in [
                "-nodefaults",
                "-no-user-config",
                "-monitor none",
                "-serial none",
                "dump-guest-core=off",
                "exit-with-parent=on",
                "-sandbox on",
            ] {
                assert!(line.contains(required), "{required} is missing");
            }
            for forbidden in [
                "-snapshot",
                "usb",
                "virtfs",
                "qmp",
                "-audio",
                "vnc",
                "spice",
            ] {
                assert!(!line.contains(forbidden), "{forbidden} is present");
            }
        }
    }

    #[test]
    fn images_are_attached_read_only() {
        let line = line(desktop());
        assert!(line.contains("node-name=root,read-only=on"));
        assert!(line.contains("file.read-only=on"));
        assert!(!line.contains("read-only=off"));
    }

    #[test]
    fn bridge_lines_never_appear_in_the_process_list() {
        let backend = backend(Arch::Arm64, Execution::Emulated);
        let mut spec = spec(gateway());
        spec.bridges = Some("obfs4 198.51.100.7:443 cert=secret".to_owned());
        let line = build(&backend, &spec).unwrap().join(" ");
        let source = if cfg!(windows) {
            Path::new("/run/channel").with_file_name("bridges")
        } else {
            PathBuf::from("/dev/stdin")
        };
        let credential = format!("mayfly.bridges,file={}", source.display());
        assert!(line.contains(&credential), "{line}");
        assert!(!line.contains("198.51.100.7"));
        assert!(!line.contains("secret"));
    }

    #[test]
    fn a_normal_start_records_nothing() {
        for line in [line(gateway()), line(desktop())] {
            assert!(!line.contains("filter-dump"));
            assert!(!line.contains("overcommit"));
            assert_eq!(line.matches("-chardev").count(), 1);
        }
    }

    #[test]
    fn the_only_channel_is_a_local_socket_with_one_port() {
        for line in [line(gateway()), line(desktop())] {
            assert!(line.contains("socket,id=channel,server=off,path=/run/channel"));
            assert_eq!(line.matches("virtserialport").count(), 1);
            let channel = line
                .split_whitespace()
                .find(|argument| argument.contains("id=channel"))
                .unwrap();
            assert!(!channel.contains("host=") && !channel.contains("port="));
        }
    }

    #[test]
    fn memory_is_locked_only_when_the_host_allows_it() {
        let backend = backend(Arch::X86_64, Execution::Accelerated(Accelerator::Kvm));
        let mut spec = spec(desktop());
        spec.lock_memory = true;
        let line = build(&backend, &spec).unwrap().join(" ");
        assert!(line.contains("-overcommit mem-lock=on"));
    }

    #[test]
    fn a_window_needs_no_clipboard_sound_or_usb_device() {
        let mut spec = spec(desktop());
        spec.screen = Some(Screen {
            width: 1440,
            height: 900,
            window: Window::Native,
        });
        for system in [System::Macos, System::Linux, System::Windows] {
            let mut backend = backend(Arch::Arm64, Execution::Accelerated(Accelerator::Hvf));
            backend.system = system;
            let line = build(&backend, &spec).unwrap().join(" ");
            assert!(line.contains("virtio-gpu-pci,edid=off,xres=1440,yres=900"));
            for forbidden in ["vdagent", "audio", "usb", "vnc", "spice", "-display none"] {
                assert!(!line.contains(forbidden), "{forbidden} is present");
            }
        }
    }

    #[test]
    fn full_screen_is_used_only_when_asked_for() {
        let backend = backend(Arch::Arm64, Execution::Accelerated(Accelerator::Hvf));
        for (window, wanted) in [(Window::Native, false), (Window::FullScreen, true)] {
            let mut spec = spec(desktop());
            spec.screen = Some(Screen::standard(window));
            let line = build(&backend, &spec).unwrap().join(" ");
            assert_eq!(line.contains(",full-screen=on"), wanted);
        }
    }

    #[test]
    fn emulation_is_used_only_when_asked_for() {
        let accelerated = backend(Arch::X86_64, Execution::Accelerated(Accelerator::Kvm));
        let emulated = backend(Arch::X86_64, Execution::Emulated);
        let fast = build(&accelerated, &spec(desktop())).unwrap().join(" ");
        let slow = build(&emulated, &spec(desktop())).unwrap().join(" ");
        assert!(fast.contains("-accel kvm") && !fast.contains("tcg"));
        assert!(slow.contains("-accel tcg"));
    }

    #[test]
    fn paths_that_could_add_options_are_refused() {
        let network = Network::Desktop {
            link: PathBuf::from("/run/link,server=on"),
        };
        let backend = backend(Arch::Arm64, Execution::Emulated);
        assert!(matches!(
            build(&backend, &spec(network)),
            Err(VmError::UnsupportedPath(_))
        ));
    }
}
