#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod system;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod system;
#[cfg(windows)]
#[path = "windows.rs"]
mod system;

use std::collections::BTreeSet;

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

pub use system::{disk, swap};

const WATCHERS: [(&str, &str); 24] = [
    ("anydesk", "AnyDesk"),
    ("cleanshot", "CleanShot"),
    ("ffmpeg", "FFmpeg"),
    ("gnome-remote-de", "GNOME Remote Desktop"),
    ("gpu-screen-reco", "GPU Screen Recorder"),
    ("kazam", "Kazam"),
    ("krfb", "KDE Desktop Sharing"),
    ("loom", "Loom"),
    ("obs", "OBS Studio"),
    ("obs64", "OBS Studio"),
    ("parsecd", "Parsec"),
    ("rustdesk", "RustDesk"),
    ("screencapture", "macOS screen capture"),
    ("screensharingagent", "macOS Screen Sharing"),
    ("screensharingd", "macOS Screen Sharing"),
    ("simplescreenrec", "SimpleScreenRecorder"),
    ("snagit", "Snagit"),
    ("snagit32", "Snagit"),
    ("teamviewer", "TeamViewer"),
    ("teamviewer_desktop", "TeamViewer"),
    ("tvnserver", "TightVNC"),
    ("wayvnc", "wayvnc"),
    ("wf-recorder", "wf-recorder"),
    ("x11vnc", "x11vnc"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Finding {
    Safe(String),
    AtRisk(String),
    Unknown(String),
}

pub fn screen_watchers() -> Finding {
    let mut system = match System::new() {
        Ok(system) => system,
        Err(error) => return Finding::Unknown(format!("programs could not be listed: {error}")),
    };
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    let names = system
        .processes()
        .values()
        .map(|process| process.name().to_string_lossy().into_owned());
    judge_watchers(names)
}

fn judge_watchers(names: impl Iterator<Item = String>) -> Finding {
    let running: BTreeSet<&str> = names
        .filter_map(|name| {
            let name = name.to_ascii_lowercase();
            let name = name.strip_suffix(".exe").unwrap_or(&name);
            WATCHERS
                .iter()
                .find(|(known, _)| *known == name)
                .map(|(_, title)| *title)
        })
        .collect();
    if running.is_empty() {
        Finding::Safe(
            "none of the well-known screen recording or sharing programs is running".to_owned(),
        )
    } else {
        let running: Vec<_> = running.into_iter().collect();
        Finding::AtRisk(format!(
            "running programs that can record the screen: {}",
            running.join(", ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_recorders_are_named_once() {
        let names = ["OBS64.exe", "obs", "zsh", "AnyDesk"];
        let finding = judge_watchers(names.into_iter().map(str::to_owned));
        assert_eq!(
            finding,
            Finding::AtRisk(
                "running programs that can record the screen: AnyDesk, OBS Studio".to_owned()
            )
        );
    }

    #[test]
    fn similar_names_are_not_accused() {
        let names = ["observer", "screencaptureui2", "loomis"];
        let finding = judge_watchers(names.into_iter().map(str::to_owned));
        assert!(matches!(finding, Finding::Safe(_)));
    }

    #[test]
    fn this_computer_gets_an_answer() {
        for finding in [disk(), swap(), screen_watchers()] {
            let (Finding::Safe(text) | Finding::AtRisk(text) | Finding::Unknown(text)) = finding;
            assert!(!text.is_empty());
        }
    }
}
