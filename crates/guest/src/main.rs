mod bridges;
mod prepare;

use std::env;
use std::process::ExitCode;

fn main() -> ExitCode {
    let command = env::args().nth(1);
    let outcome = match command.as_deref() {
        Some("prepare-tor") => prepare::run(),
        _ => {
            eprintln!("usage: mayfly-guest prepare-tor");
            return ExitCode::from(2);
        }
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("mayfly-guest: {error}");
            ExitCode::FAILURE
        }
    }
}
