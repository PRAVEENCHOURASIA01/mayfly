use std::io::{self, BufRead};
use std::path::Path;
use std::thread;
use std::time::Duration;

use crate::pair::Pair;
use crate::support::Outcome;

const LIMIT: Duration = Duration::from_secs(100);
const MEMORY: u32 = 3072;

pub fn run(images: &Path, evidence: &Path) -> Outcome<bool> {
    let mut pair = Pair::start(images, MEMORY)?;
    pair.wait_until_ready()?;
    for line in io::stdin().lock().lines() {
        let line = line?;
        println!("> {line}");
        match line.split_once(' ') {
            Some(("screenshot", name)) => pair.control.screenshot(&evidence.join(name))?,
            Some(("sleep", seconds)) => thread::sleep(Duration::from_secs(seconds.parse()?)),
            Some(("gateway", command)) => {
                println!("{}", pair.gateway_shell.run(command, LIMIT)?.join("\n"));
            }
            _ => println!("{}", pair.desktop_shell.run(&line, LIMIT)?.join("\n")),
        }
    }
    Ok(true)
}
