mod capture;
mod commands;
mod control;
mod courier;
mod cycles;
mod desktop;
mod gateway;
mod isolation;
mod marker;
mod pair;
mod program;
mod shell;
mod signatures;
mod support;

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: vmtests isolation <testkit> [--hold]\n       vmtests gateway <testkit> <images> <relay-list> [bridge]\n       vmtests desktop <images> <relay-list> <evidence> <memory-in-MiB>\n       vmtests shell <images> <evidence>\n       vmtests marker <home> <public-key> normal|burn|crash|killed\n       vmtests signatures <signed-images> <public-key> <architecture>\n       vmtests commands|crashes <home> <public-key>\n       vmtests cycles <count> <public-key> <home>...\n       vmtests courier <home> <public-key> <architecture> <https-address>...";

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
        ["marker", home, key, how] => marker::run(&PathBuf::from(home), &PathBuf::from(key), how),
        ["signatures", folder, key, architecture] => {
            signatures::run(&PathBuf::from(folder), &PathBuf::from(key), architecture)
        }
        ["commands", home, key] => commands::run(&PathBuf::from(home), &PathBuf::from(key)),
        ["crashes", home, key] => commands::crashes(&PathBuf::from(home), &PathBuf::from(key)),
        ["cycles", total, key, homes @ ..] if !homes.is_empty() => match total.parse() {
            Ok(total) => cycles::run(total, &PathBuf::from(key), homes),
            Err(error) => Err(error.into()),
        },
        ["courier", home, key, architecture, addresses @ ..] if !addresses.is_empty() => {
            courier::run(
                &PathBuf::from(home),
                &PathBuf::from(key),
                architecture,
                addresses,
            )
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
