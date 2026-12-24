mod capture;
mod control;
mod desktop;
mod gateway;
mod isolation;
mod marker;
mod pair;
mod shell;
mod signatures;
mod support;

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: vmtests isolation <testkit> [--hold]\n       vmtests gateway <testkit> <images> <relay-list> [bridge]\n       vmtests desktop <images> <relay-list> <evidence> <memory-in-MiB>\n       vmtests shell <images> <evidence>\n       vmtests marker <images> normal|burn|crash|hold\n       vmtests signatures <signed-images> <public-key> <architecture>";

fn main() -> ExitCode {
    let words: Vec<String> = env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let outcome = match words.as_slice() {
        ["isolation", kit] => isolation::run(&PathBuf::from(kit), false),
        ["isolation", kit, "--hold"] => isolation::run(&PathBuf::from(kit), true),
        ["gateway", kit, images, relays, rest @ ..] => gateway::run(
            &PathBuf::from(kit),
            &PathBuf::from(images),
            &PathBuf::from(relays),
            rest.first().copied(),
        ),
        ["desktop", images, relays, evidence, memory] => match memory.parse() {
            Ok(memory) => desktop::run(
                &PathBuf::from(images),
                &PathBuf::from(relays),
                &PathBuf::from(evidence),
                memory,
            ),
            Err(error) => Err(error.into()),
        },
        ["shell", images, evidence] => shell::run(&PathBuf::from(images), &PathBuf::from(evidence)),
        ["marker", images, how] => marker::run(&PathBuf::from(images), how),
        ["signatures", folder, key, architecture] => {
            signatures::run(&PathBuf::from(folder), &PathBuf::from(key), architecture)
        }
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match outcome {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("vmtests: {error}");
            ExitCode::FAILURE
        }
    }
}
