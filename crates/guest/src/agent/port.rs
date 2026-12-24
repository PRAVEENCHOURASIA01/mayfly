use std::fs::{File, OpenOptions};
use std::io::{self, BufReader};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use mayfly_channel::{ChannelError, FrameReader, FromGuest, Role, ToGuest, write_frame};

const PORT: &str = "/dev/virtio-ports/mayfly";

#[derive(Clone, Debug)]
pub struct Port(Arc<Mutex<File>>);

impl Port {
    pub fn open(role: Role) -> Result<(Self, Receiver<ToGuest>), ChannelError> {
        let file = OpenOptions::new().read(true).write(true).open(PORT)?;
        let mut input = FrameReader::new(BufReader::new(file.try_clone()?));
        let port = Port(Arc::new(Mutex::new(file)));
        port.send(&FromGuest::Hello(role))?;
        let (sender, requests) = mpsc::channel();
        thread::spawn(move || {
            loop {
                match input.read() {
                    Ok(request) => {
                        if sender.send(request).is_err() {
                            return;
                        }
                    }
                    Err(error) => {
                        eprintln!("mayfly-guest: {error}");
                        return;
                    }
                }
            }
        });
        Ok((port, requests))
    }

    pub fn send(&self, message: &FromGuest) -> Result<(), ChannelError> {
        let mut file = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        write_frame(&mut *file, message)
    }
}

pub fn closed() -> io::Error {
    io::Error::new(io::ErrorKind::BrokenPipe, "the host closed the channel")
}
