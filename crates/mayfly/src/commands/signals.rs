use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

#[derive(Clone, Debug, Default)]
pub struct Signals {
    interrupts: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
}

impl Signals {
    #[cfg(unix)]
    pub fn listen() -> io::Result<Self> {
        use signal_hook::consts::{SIGHUP, SIGINT, SIGQUIT, SIGTERM};
        use signal_hook::iterator::Signals as Incoming;

        let signals = Signals::default();
        let heard = signals.clone();
        let mut incoming = Incoming::new([SIGINT, SIGTERM, SIGHUP, SIGQUIT])?;
        std::thread::spawn(move || {
            for signal in incoming.forever() {
                if signal == SIGINT {
                    heard.interrupts.fetch_add(1, Ordering::AcqRel);
                } else {
                    heard.stop.store(true, Ordering::Release);
                }
            }
        });
        Ok(signals)
    }

    #[cfg(windows)]
    pub fn listen() -> io::Result<Self> {
        let signals = Signals::default();
        let heard = signals.clone();
        ctrlc::set_handler(move || {
            heard.interrupts.fetch_add(1, Ordering::AcqRel);
        })
        .map_err(io::Error::other)?;
        Ok(signals)
    }

    pub fn interrupts(&self) -> usize {
        self.interrupts.load(Ordering::Acquire)
    }

    pub fn must_stop(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }
}
