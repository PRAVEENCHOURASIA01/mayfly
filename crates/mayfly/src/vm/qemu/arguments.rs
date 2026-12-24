use std::path::Path;

use super::{Execution, QemuBackend};
use crate::host::Arch;
use crate::host::accelerator::Accelerator;
use crate::vm::{Console, MachineSpec, Network, VmError};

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
    arguments.option("-display", "none");
    arguments.option("-monitor", "none");
    if backend.features.exit_with_parent {
        arguments.option("-run-with", "exit-with-parent=on");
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
    console(&mut arguments, spec.console);
    network(&mut arguments, &spec.network)?;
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

fn console(arguments: &mut Arguments, console: Console) {
    match console {
        Console::Off => arguments.option("-serial", "none"),
        Console::Captured => {
            arguments.option("-chardev", "stdio,id=console,signal=off");
            arguments.option("-serial", "chardev:console");
        }
    }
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
            console: Console::Off,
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
