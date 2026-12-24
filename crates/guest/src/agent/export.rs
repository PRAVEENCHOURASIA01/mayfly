use std::fs::{File, OpenOptions};
use std::io::{self, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use mayfly_channel::{ChannelError, ExportRefusal, FromGuest, GuestPath, LONGEST_PAYLOAD};
use rustix::fs::OFlags;

use super::port::Port;

const HOME: &str = "/home/user";

#[derive(Debug)]
pub struct Exporter {
    port: Port,
    busy: Arc<AtomicBool>,
}

impl Exporter {
    pub fn new(port: Port) -> Self {
        Exporter {
            port,
            busy: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn start(&self, path: GuestPath) -> Result<(), ChannelError> {
        if self.busy.swap(true, Ordering::AcqRel) {
            return self
                .port
                .send(&FromGuest::ExportRefused(ExportRefusal::Busy));
        }
        let port = self.port.clone();
        let busy = Arc::clone(&self.busy);
        thread::spawn(move || {
            if let Err(error) = send_file(&port, &path) {
                eprintln!("mayfly-guest: {error}");
            }
            busy.store(false, Ordering::Release);
        });
        Ok(())
    }
}

fn send_file(port: &Port, path: &GuestPath) -> Result<(), ChannelError> {
    let (mut file, size) = match open(path) {
        Ok(opened) => opened,
        Err(refusal) => return port.send(&FromGuest::ExportRefused(refusal)),
    };
    port.send(&FromGuest::ExportStart { size })?;
    let mut left = size;
    let mut block = vec![0; LONGEST_PAYLOAD];
    while left > 0 {
        let wanted = usize::try_from(left).map_or(block.len(), |left| left.min(block.len()));
        match file.read(&mut block[..wanted]) {
            Ok(count) if count > 0 => {
                left -= count as u64;
                port.send(&FromGuest::ExportData(block[..count].to_vec()))?;
            }
            _ => return port.send(&FromGuest::ExportRefused(ExportRefusal::Changed)),
        }
    }
    port.send(&FromGuest::ExportEnd)
}

fn open(path: &GuestPath) -> Result<(File, u64), ExportRefusal> {
    let flags = OFlags::NONBLOCK | OFlags::NOCTTY;
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(flags.bits() as i32)
        .open(Path::new(HOME).join(path.as_str()))
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => ExportRefusal::Missing,
            _ => ExportRefusal::Unreadable,
        })?;
    let facts = file.metadata().map_err(|_| ExportRefusal::Unreadable)?;
    if facts.is_file() {
        Ok((file, facts.len()))
    } else {
        Err(ExportRefusal::NotAFile)
    }
}
