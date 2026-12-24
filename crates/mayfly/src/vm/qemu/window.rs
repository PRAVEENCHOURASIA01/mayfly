use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::Command;

use crate::host::System;
use crate::vm::{MachineSpec, Window};

const STYLE: &str = "window > box { min-width: 960px; min-height: 600px; }\n";

pub fn prepare(system: System, spec: &MachineSpec, command: &mut Command) -> io::Result<()> {
    if let Some(folder) = settings(system, spec) {
        let style = folder.join("gtk-3.0");
        fs::create_dir_all(&style)?;
        fs::write(style.join("gtk.css"), STYLE)?;
        command.env("XDG_CONFIG_HOME", folder);
    }
    Ok(())
}

fn settings(system: System, spec: &MachineSpec) -> Option<PathBuf> {
    let shown = spec
        .screen
        .is_some_and(|screen| matches!(screen.window, Window::Native | Window::FullScreen));
    if system == System::Macos || !shown {
        return None;
    }
    spec.channel
        .as_deref()
        .map(|channel| channel.with_file_name("window"))
}
