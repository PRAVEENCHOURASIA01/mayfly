use std::io::{self, Write};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use mayfly_os::vm::Role;
use rustix::process::Signal;

use crate::program::{Program, gone};
use crate::support::{Console, Outcome, random_word};

const BOOT_LIMIT: Duration = Duration::from_secs(40);
const SHORT: Duration = Duration::from_secs(20);
const PLACES: [&str; 4] = [
    "/home/user/Documents/marker",
    "/tmp/marker",
    "/var/tmp/marker",
    "/etc/marker",
];

pub fn run(home: &Path, key: &Path, how: &str) -> Outcome<bool> {
    let program = Program::new(home, key)?;
    let mut session = program.up(&[])?;
    session.wait_for("Desktop: ready", BOOT_LIMIT)?;
    let folder = session.folder()?;
    let mut desktop = session.console(Role::Desktop)?;
    let mut control = session.control()?;
    let marker = format!("mfmarker{:016x}{:016x}", random_word(), random_word());
    desktop.run("mkdir -p /home/user/Documents", SHORT)?;
    for place in PLACES {
        desktop.run(&format!("echo {marker} >{place}"), SHORT)?;
    }
    wait_for(&mut desktop, "pgrep -x waybar")?;
    thread::sleep(Duration::from_secs(1));
    control.press(&["meta_l", "ret"])?;
    wait_for(&mut desktop, "pgrep -x foot")?;
    thread::sleep(Duration::from_secs(1));
    control.enter(&format!("mkdir {marker}"))?;
    wait_for(&mut desktop, &format!("test -d /home/user/{marker}"))?;
    println!("MARKER {marker}");
    io::stdout().flush()?;

    match how {
        "normal" => drop(desktop.run("systemctl poweroff", SHORT)),
        "burn" => drop(program.run(&["burn"])?),
        "crash" => session.signal(Signal::ABORT)?,
        "killed" => session.signal(Signal::KILL)?,
        other => return Err(format!("{other} is not a way to end a session").into()),
    }
    let stopped = gone(&folder, SHORT)?;
    let ended = session.finish(SHORT)?;
    eprintln!("{}", ended.summary());
    Ok(stopped.is_some())
}

fn wait_for(desktop: &mut Console, command: &str) -> Outcome<()> {
    let deadline = Instant::now() + SHORT;
    while Instant::now() < deadline {
        let output = desktop.run(command, SHORT)?;
        if output.last().is_some_and(|status| status == "status 0") {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(100));
    }
    Err(format!("the desktop never satisfied {command:?}").into())
}
