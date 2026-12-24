mod capture;
mod gateway;
mod isolation;
mod support;

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: vmtests isolation <testkit> [--hold]\n       vmtests gateway <testkit> <images> <relay-list> [bridge]";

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
