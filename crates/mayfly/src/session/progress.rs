use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(60);
const DONE: u8 = 100;

#[derive(Debug)]
pub struct TorProgress {
    percent: u8,
    since: Instant,
    told: bool,
}

impl TorProgress {
    pub fn new(now: Instant) -> Self {
        TorProgress {
            percent: 0,
            since: now,
            told: false,
        }
    }

    pub fn reached(&mut self, percent: u8, now: Instant) {
        if percent != self.percent {
            *self = TorProgress {
                percent,
                since: now,
                told: false,
            };
        }
    }

    pub fn stalled(&mut self, now: Instant) -> bool {
        let stalled = !self.told
            && self.percent < DONE
            && now.saturating_duration_since(self.since) >= PATIENCE;
        self.told |= stalled;
        stalled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stall_is_told_once_until_there_is_progress() {
        let start = Instant::now();
        let mut progress = TorProgress::new(start);
        progress.reached(66, start);
        progress.reached(66, start + PATIENCE / 2);
        assert!(!progress.stalled(start + PATIENCE / 2));
        assert!(progress.stalled(start + PATIENCE));
        assert!(!progress.stalled(start + PATIENCE * 2));
        progress.reached(75, start + PATIENCE * 2);
        assert!(!progress.stalled(start + PATIENCE * 2));
        assert!(progress.stalled(start + PATIENCE * 3));
    }

    #[test]
    fn a_finished_start_never_stalls() {
        let start = Instant::now();
        let mut progress = TorProgress::new(start);
        progress.reached(DONE, start);
        assert!(!progress.stalled(start + PATIENCE * 100));
    }
}
