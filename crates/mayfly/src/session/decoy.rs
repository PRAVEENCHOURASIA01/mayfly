use std::io;
use std::net::{Ipv4Addr, TcpListener, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread;
use std::time::Duration;

const PAUSE: Duration = Duration::from_millis(20);
const DOCUMENTATION_ADDRESS: (Ipv4Addr, u16) = (Ipv4Addr::new(192, 0, 2, 1), 9);

#[derive(Debug)]
pub struct Decoy {
    pub port: u16,
    pub lan: Ipv4Addr,
    reached: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
}

impl Decoy {
    pub fn open() -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        listener.set_nonblocking(true)?;
        let decoy = Decoy {
            port: listener.local_addr()?.port(),
            lan: lan_address(),
            reached: Arc::new(AtomicU32::new(0)),
            stop: Arc::new(AtomicBool::new(false)),
        };
        let reached = Arc::clone(&decoy.reached);
        let stop = Arc::clone(&decoy.stop);
        thread::spawn(move || {
            while !stop.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok(_) => {
                        reached.fetch_add(1, Ordering::AcqRel);
                    }
                    Err(_) => thread::sleep(PAUSE),
                }
            }
        });
        Ok(decoy)
    }

    pub fn reached(&self) -> u32 {
        self.reached.load(Ordering::Acquire)
    }
}

impl Drop for Decoy {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

fn lan_address() -> Ipv4Addr {
    let found = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).and_then(|socket| {
        socket.connect(DOCUMENTATION_ADDRESS)?;
        socket.local_addr()
    });
    match found {
        Ok(std::net::SocketAddr::V4(address)) if !address.ip().is_unspecified() => *address.ip(),
        _ => Ipv4Addr::LOCALHOST,
    }
}

#[cfg(test)]
mod tests {
    use std::net::TcpStream;
    use std::time::Instant;

    use super::*;

    #[test]
    fn a_connection_is_counted() {
        let decoy = Decoy::open().unwrap();
        assert_eq!(decoy.reached(), 0);
        TcpStream::connect((Ipv4Addr::LOCALHOST, decoy.port)).unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while decoy.reached() == 0 && Instant::now() < deadline {
            thread::sleep(PAUSE);
        }
        assert_eq!(decoy.reached(), 1);
    }
}
