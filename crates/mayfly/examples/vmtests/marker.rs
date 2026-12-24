use std::io::{self, Write};
use std::path::Path;
use std::process;
use std::thread;
use std::time::{Duration, Instant};

use crate::pair::Pair;
use crate::support::{Outcome, random_word};

const SHORT: Duration = Duration::from_secs(20);
const MEMORY: u32 = 1536;
const PLACES: [&str; 4] = [
    "/home/user/Documents/marker",
    "/tmp/marker",
    "/var/tmp/marker",
    "/etc/marker",
];

pub fn run(images: &Path, how: &str) -> Outcome<bool> {
    let mut pair = Pair::start(images, MEMORY)?;
    pair.wait_until_ready()?;
    let marker = format!("mfmarker{:016x}{:016x}", random_word(), random_word());
    for place in PLACES {
        pair.desktop_shell
            .run(&format!("echo {marker} >{place}"), SHORT)?;
    }
    wait_for(&mut pair, "pgrep -x waybar")?;
    thread::sleep(Duration::from_secs(1));
    pair.control.press(&["meta_l", "ret"])?;
    wait_for(&mut pair, "pgrep -x foot")?;
    thread::sleep(Duration::from_secs(1));
    pair.control.enter(&format!("mkdir {marker}"))?;
    wait_for(&mut pair, &format!("test -d /home/user/{marker}"))?;

    println!(
        "MARKER {marker} {} {} {}",
        process::id(),
        pair.gateway.process_id(),
        pair.desktop.process_id()
    );
    io::stdout().flush()?;
    match how {
        "normal" => {
            pair.desktop_shell.run("systemctl poweroff", SHORT).ok();
            let deadline = Instant::now() + SHORT;
            while pair.desktop.is_running()? {
                if Instant::now() > deadline {
                    return Err("the desktop did not shut down".into());
                }
                thread::sleep(Duration::from_millis(50));
            }
            pair.kill()?;
        }
        "burn" => {
            pair.kill()?;
        }
        "crash" => process::abort(),
        "hold" => thread::sleep(Duration::from_secs(60)),
        other => return Err(format!("{other} is not a way to end a session").into()),
    }
    Ok(true)
}

fn wait_for(pair: &mut Pair, command: &str) -> Outcome<()> {
    let deadline = Instant::now() + SHORT;
    while Instant::now() < deadline {
        let output = pair.desktop_shell.run(command, SHORT)?;
        if output.last().is_some_and(|status| status == "status 0") {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(100));
    }
    Err(format!("the desktop never satisfied {command:?}").into())
}
