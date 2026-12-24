mod cli;
mod doctor;
mod exit;
mod host;

use std::process::ExitCode;

fn main() -> ExitCode {
    cli::run()
}
