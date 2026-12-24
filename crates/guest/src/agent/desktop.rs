use std::error::Error;
use std::path::Path;
use std::sync::mpsc::RecvTimeoutError;
use std::thread;
use std::time::Duration;

use mayfly_channel::{FromGuest, Role, ToGuest};

use super::port::{Port, closed};
use super::{export, health, probes};

const SCREEN_SOCKET: &str = "/run/user/1000/wayland-0";
const WHILE_STARTING: Duration = Duration::from_millis(200);
const WHILE_RUNNING: Duration = Duration::from_secs(1);

pub fn run() -> Result<(), Box<dyn Error>> {
    let (port, requests) = Port::open(Role::Desktop)?;
    let exporter = export::Exporter::new(port.clone());
    let mut ready = false;
    loop {
        let pause = if ready { WHILE_RUNNING } else { WHILE_STARTING };
        match requests.recv_timeout(pause) {
            Ok(ToGuest::RunProbes {
                address,
                port: number,
            }) => {
                let port = port.clone();
                thread::spawn(move || {
                    if let Err(error) = probes::run(&port, address, number) {
                        eprintln!("mayfly-guest: {error}");
                    }
                });
            }
            Ok(ToGuest::Export(path)) => exporter.start(path)?,
            Ok(other) => eprintln!("mayfly-guest: the desktop does not answer {other:?}"),
            Err(RecvTimeoutError::Timeout) => {
                ready = Path::new(SCREEN_SOCKET).exists();
                port.send(&FromGuest::Health(health::read(ready)?))?;
            }
            Err(RecvTimeoutError::Disconnected) => return Err(closed().into()),
        }
    }
}
