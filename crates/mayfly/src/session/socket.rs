use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(unix)]
pub use std::os::unix::net::{UnixListener as Listener, UnixStream as Stream};
#[cfg(windows)]
pub use uds_windows::{UnixListener as Listener, UnixStream as Stream};

use crate::trouble;

const PAUSE: Duration = Duration::from_millis(2);

#[derive(Debug)]
pub struct OnePeer {
    listener: Listener,
    path: PathBuf,
}

impl OnePeer {
    pub fn bind(path: &Path) -> io::Result<Self> {
        let listener = Listener::bind(path)?;
        listener.set_nonblocking(true)?;
        Ok(OnePeer {
            listener,
            path: path.to_owned(),
        })
    }

    pub fn accept(self, limit: Duration) -> io::Result<Stream> {
        let deadline = Instant::now() + limit;
        loop {
            match self.listener.accept() {
                Ok((stream, _)) => {
                    stream.set_nonblocking(false)?;
                    return Ok(stream);
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
                Err(error) => return Err(error),
            }
            if Instant::now() > deadline {
                return Err(io::ErrorKind::TimedOut.into());
            }
            thread::sleep(PAUSE);
        }
    }
}

impl Drop for OnePeer {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_file(&self.path)
            && error.kind() != io::ErrorKind::NotFound
        {
            trouble::report(format_args!(
                "{} could not be removed: {error}",
                self.path.display()
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::SessionDirectory;

    #[test]
    fn only_one_peer_can_ever_join() {
        let directory = SessionDirectory::create().unwrap();
        let path = directory.path().join("one.sock");
        let peer = OnePeer::bind(&path).unwrap();
        let _first = Stream::connect(&path).unwrap();
        peer.accept(Duration::from_secs(1)).unwrap();
        assert!(!path.exists());
        assert!(Stream::connect(&path).is_err());
    }

    #[test]
    fn a_missing_peer_does_not_block_forever() {
        let directory = SessionDirectory::create().unwrap();
        let peer = OnePeer::bind(&directory.path().join("none.sock")).unwrap();
        assert!(peer.accept(Duration::from_millis(20)).is_err());
    }
}
