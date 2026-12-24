use std::io;
use std::path::Path;
use std::process::{Command, Stdio};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Features {
    pub exit_with_parent: bool,
    pub system_call_filter: bool,
    pub memory_dump_control: bool,
}

impl Features {
    pub fn probe(binary: &Path) -> io::Result<Self> {
        let output = Command::new(binary)
            .arg("-help")
            .stdin(Stdio::null())
            .output()?;
        Ok(Self::read(&String::from_utf8_lossy(&output.stdout)))
    }

    fn read(help: &str) -> Self {
        Features {
            exit_with_parent: cfg!(unix) && help.contains("exit-with-parent=on|off"),
            system_call_filter: cfg!(target_os = "linux") && help.contains("-sandbox on"),
            memory_dump_control: cfg!(target_os = "linux"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_help_text_offers_no_optional_switches() {
        let features = Features::read("usage: qemu");
        assert!(!features.exit_with_parent);
        assert!(!features.system_call_filter);
    }

    #[cfg(unix)]
    #[test]
    fn exit_with_parent_is_found_in_help_text() {
        let help = "-run-with [async-teardown=on|off][,chroot=dir]\n [,exit-with-parent=on|off]";
        assert!(Features::read(help).exit_with_parent);
    }
}
