mod clocks;
#[cfg(target_os = "macos")]
mod macos;

use std::sync::mpsc::{self, SyncSender};
use std::thread;
use std::time::Duration;

use super::supervisor::{Event, Power};

const PERIOD: Duration = Duration::from_secs(1);
const SHORTEST_SLEEP: Duration = Duration::from_secs(3);
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const STOP_LIMIT: Duration = Duration::from_secs(5);

pub fn watch(events: SyncSender<Event>) {
    #[cfg(target_os = "macos")]
    macos::watch(events.clone());
    thread::spawn(move || {
        let Some(mut before) = clocks::time_asleep() else {
            return;
        };
        loop {
            thread::sleep(PERIOD);
            let Some(now) = clocks::time_asleep() else {
                return;
            };
            let asleep = now.saturating_sub(before);
            before = now;
            if asleep >= SHORTEST_SLEEP
                && events.send(Event::Power(Power::Woke { asleep })).is_err()
            {
                return;
            }
        }
    });
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn stop_before_sleep(events: &SyncSender<Event>) {
    let (ready, stopped) = mpsc::channel();
    if events.send(Event::Power(Power::Sleeping { ready })).is_ok() {
        stopped.recv_timeout(STOP_LIMIT).ok();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::sync_channel;
    use std::time::Instant;

    use super::*;

    #[test]
    fn sleep_waits_until_the_machines_have_stopped() {
        let (events, incoming) = sync_channel(1);
        let supervisor = thread::spawn(move || {
            let Ok(Event::Power(Power::Sleeping { ready })) = incoming.recv() else {
                return false;
            };
            thread::sleep(Duration::from_millis(50));
            ready.send(()).is_ok()
        });
        let started = Instant::now();
        stop_before_sleep(&events);
        assert!(started.elapsed() >= Duration::from_millis(50));
        assert!(supervisor.join().unwrap());
    }

    #[test]
    fn an_ended_session_does_not_delay_sleep() {
        let (events, incoming) = sync_channel(1);
        drop(incoming);
        let started = Instant::now();
        stop_before_sleep(&events);
        assert!(started.elapsed() < Duration::from_millis(500));
    }
}
