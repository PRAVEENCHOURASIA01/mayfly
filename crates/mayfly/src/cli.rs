use std::io::{self, Write};
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use crate::doctor;
use crate::exit::Exit;

#[derive(Debug, Parser)]
#[command(
    name = "mayfly",
    version,
    about = "Disposable private desktop sessions whose only path to the internet is the Tor network",
    after_help = "Mayfly does not make anyone untraceable. Read docs/LIMITATIONS.md before relying on it.\nNot endorsed or sponsored by, or affiliated with, the Tor Project."
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    #[command(about = "Check whether this computer can run a session, and what puts one at risk")]
    Doctor {
        #[arg(long, help = "Print the report as JSON")]
        json: bool,
    },
}

pub fn run() -> ExitCode {
    let outcome = match Cli::parse().command {
        Command::Doctor { json } => run_doctor(json),
    };
    match outcome {
        Ok(exit) => exit.into(),
        Err(error) => {
            eprintln!("mayfly: {error}");
            Exit::Failure.into()
        }
    }
}

fn run_doctor(json: bool) -> io::Result<Exit> {
    let report = doctor::examine();
    let mut out = io::stdout().lock();
    if json {
        serde_json::to_writer_pretty(&mut out, &report)?;
        writeln!(out)?;
    } else {
        doctor::render(&report, &mut out)?;
    }
    Ok(if report.ready {
        Exit::Success
    } else {
        Exit::HostNotReady
    })
}
