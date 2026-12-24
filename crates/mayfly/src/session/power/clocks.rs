use std::time::Duration;

#[cfg(target_os = "macos")]
pub fn time_asleep() -> Option<Duration> {
    use std::sync::OnceLock;
    use std::time::Instant;

    use rustix::time::{ClockId, clock_gettime};

    static START: OnceLock<(Instant, Duration)> = OnceLock::new();
    let whole = Duration::try_from(clock_gettime(ClockId::Monotonic)).ok()?;
    let (awake_start, whole_start) = *START.get_or_init(|| (Instant::now(), whole));
    Some(
        whole
            .saturating_sub(whole_start)
            .saturating_sub(awake_start.elapsed()),
    )
}

#[cfg(target_os = "linux")]
pub fn time_asleep() -> Option<Duration> {
    use rustix::time::{ClockId, clock_gettime};

    let whole = Duration::try_from(clock_gettime(ClockId::Boottime)).ok()?;
    let awake = Duration::try_from(clock_gettime(ClockId::Monotonic)).ok()?;
    Some(whole.saturating_sub(awake))
}

#[cfg(windows)]
pub fn time_asleep() -> Option<Duration> {
    use windows_sys::Win32::System::SystemInformation::GetTickCount64;
    use windows_sys::Win32::System::WindowsProgramming::QueryUnbiasedInterruptTime;

    let whole = Duration::from_millis(unsafe { GetTickCount64() });
    let mut hundred_nanoseconds = 0;
    if unsafe { QueryUnbiasedInterruptTime(&mut hundred_nanoseconds) } == 0 {
        return None;
    }
    let awake = Duration::from_micros(hundred_nanoseconds / 10);
    Some(whole.saturating_sub(awake))
}

#[cfg(test)]
mod tests {
    use std::thread;

    use super::*;

    #[test]
    fn a_computer_that_stays_awake_shows_no_sleep() {
        let before = time_asleep().unwrap();
        thread::sleep(Duration::from_millis(100));
        let after = time_asleep().unwrap();
        assert!(after.saturating_sub(before) < Duration::from_millis(50));
    }
}
