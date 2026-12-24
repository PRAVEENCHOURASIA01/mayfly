use std::fs;
use std::io;

use mayfly_channel::Health;

const KIB: u64 = 1024;

pub fn read(ready: bool) -> io::Result<Health> {
    let memory = fs::read_to_string("/proc/meminfo")?;
    let uptime = fs::read_to_string("/proc/uptime")?;
    Ok(Health {
        ready,
        uptime_seconds: uptime
            .split('.')
            .next()
            .and_then(|seconds| seconds.parse().ok())
            .unwrap_or(0),
        memory_total: field(&memory, "MemTotal:"),
        memory_available: field(&memory, "MemAvailable:"),
    })
}

fn field(memory: &str, name: &str) -> u64 {
    memory
        .lines()
        .find_map(|line| line.strip_prefix(name))
        .and_then(|rest| rest.trim().strip_suffix(" kB"))
        .and_then(|number| number.parse::<u64>().ok())
        .map_or(0, |kib| kib * KIB)
}
