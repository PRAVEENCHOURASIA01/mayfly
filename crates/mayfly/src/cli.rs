use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::Shell;

use crate::commands::{
    Outcome, bridge, burn, doctor, export, leaktest, newid, status, uninstall, up, update, verify,
};
use crate::exit::Exit;

const AFTER_HELP: &str = "Exit codes: 0 success, 1 failure, 2 wrong usage, 3 this computer cannot run a session,\n4 no session is running, 5 a session is already running, 6 images not verified, 7 leak found.\n\nMayfly does not make anyone untraceable. Not independently audited.\nNot endorsed or sponsored by, or affiliated with, the Tor Project.";

#[derive(Debug, Parser)]
#[command(
    name = "mayfly",
    version,
    about = "Disposable private desktop sessions whose only path to the internet is the Tor network",
    after_help = AFTER_HELP
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    #[command(about = "Start a session and watch it")]
    Up {
        #[arg(long, help = "Use a 2 GB desktop instead of a 4 GB one")]
        lite: bool,
        #[arg(
            long,
            value_enum,
            value_name = "TYPE",
            help = "Reach the Tor network through bridges, for this session only"
        )]
        bridge: Option<bridge::Choice>,
        #[arg(long, help = "Keep the session when this computer sleeps")]
        keep_on_sleep: bool,
        #[arg(
            long,
            help = "Open the desktop on the whole screen instead of in a window"
        )]
        full_screen: bool,
        #[arg(long, help = "Run very slowly when hardware virtualization is missing")]
        allow_emulation: bool,
        #[arg(
            long,
            help = "Start images older than the newest this computer has accepted, this once"
        )]
        allow_older_release: bool,
        #[arg(long, help = "Print plain lines instead of the dashboard")]
        plain: bool,
        #[arg(long, help = "Leave out the animation at the end")]
        no_anim: bool,
        #[arg(
            long,
            value_enum,
            value_name = "NAME",
            help = "Colors of the dashboard, for this session only"
        )]
        theme: Option<up::ThemeName>,
    },
    #[command(about = "Show the running session")]
    Status {
        #[arg(long, help = "Print as JSON")]
        json: bool,
    },
    #[command(about = "Rebuild the desktop with new circuits")]
    Newid {
        #[arg(long, short, help = "Do not ask first")]
        yes: bool,
    },
    #[command(about = "Kill the running session at once, without asking")]
    Burn,
    #[command(about = "Copy one file out of the desktop, encrypted with age")]
    Export {
        #[arg(help = "Path in the desktop, relative to its home folder")]
        file: String,
        #[arg(long, short, help = "Where to save the encrypted file")]
        output: Option<PathBuf>,
        #[arg(
            long = "recipient",
            short,
            value_name = "AGE1PQ1...",
            help = "Encrypt to this post-quantum age recipient instead of a passphrase. May be repeated"
        )]
        recipients: Vec<String>,
    },
    #[command(about = "Choose how new sessions reach the Tor network")]
    Bridge {
        #[command(subcommand)]
        action: Option<bridge::Action>,
    },
    #[command(about = "Check whether this computer can run a session, and what puts one at risk")]
    Doctor {
        #[arg(long, help = "Print as JSON")]
        json: bool,
    },
    #[command(about = "Test the running session for paths around the Tor network")]
    Leaktest {
        #[arg(long, help = "Print as JSON")]
        json: bool,
    },
    #[command(about = "Check the signature and hashes of the installed images")]
    Verify {
        #[arg(long, help = "Print as JSON")]
        json: bool,
        #[arg(long, help = "Accept images older than the newest accepted ones")]
        allow_older_release: bool,
    },
    #[command(about = "Download the newest signed release through the gateway's Tor connection")]
    Update {
        #[arg(
            long,
            help = "Download without the Tor network. Needed once, when no images are installed"
        )]
        direct: bool,
        #[arg(long, help = "Only show whether a newer release exists")]
        check: bool,
        #[arg(long, requires = "check", help = "Print as JSON")]
        json: bool,
        #[arg(
            long,
            value_enum,
            value_name = "TYPE",
            conflicts_with = "direct",
            help = "Reach the Tor network through bridges, for this download only"
        )]
        bridge: Option<bridge::Choice>,
        #[arg(long, help = "Run very slowly when hardware virtualization is missing")]
        allow_emulation: bool,
    },
    #[command(about = "Remove everything Mayfly created on this computer")]
    Uninstall {
        #[arg(long, short, help = "Do not ask first")]
        yes: bool,
        #[arg(long, help = "Only show what would be removed")]
        dry_run: bool,
    },
    #[command(about = "Print shell completions")]
    Completions { shell: Shell },
    #[command(about = "Write the manual pages into a folder", hide = true)]
    Manual { folder: PathBuf },
}

pub fn run() -> ExitCode {
    match dispatch(Cli::parse().command) {
        Ok(exit) => exit.into(),
        Err(error) => {
            eprintln!("mayfly: {error}");
            error.exit.into()
        }
    }
}

fn dispatch(command: Command) -> Outcome {
    match command {
        Command::Up {
            lite,
            bridge,
            keep_on_sleep,
            full_screen,
            allow_emulation,
            allow_older_release,
            plain,
            no_anim,
            theme,
        } => up::run(&up::Options {
            lite,
            bridge,
            allow_emulation,
            allow_older_release,
            keep_on_sleep,
            full_screen,
            plain,
            no_anim,
            theme,
        }),
        Command::Status { json } => status::run(json),
        Command::Newid { yes } => newid::run(yes),
        Command::Burn => burn::run(),
        Command::Export {
            file,
            output,
            recipients,
        } => export::run(&export::Options {
            file,
            output,
            recipients,
        }),
        Command::Bridge { action } => bridge::run(action),
        Command::Doctor { json } => doctor::run(json),
        Command::Leaktest { json } => leaktest::run(json),
        Command::Verify {
            json,
            allow_older_release,
        } => verify::run(json, allow_older_release),
        Command::Update {
            direct,
            check,
            json,
            bridge,
            allow_emulation,
        } => update::run(&update::Options {
            direct,
            check,
            json,
            bridge,
            allow_emulation,
        }),
        Command::Uninstall { yes, dry_run } => uninstall::run(yes, dry_run),
        Command::Completions { shell } => {
            clap_complete::generate(shell, &mut Cli::command(), "mayfly", &mut io::stdout());
            Ok(Exit::Success)
        }
        Command::Manual { folder } => {
            clap_mangen::generate_to(Cli::command(), folder)?;
            Ok(Exit::Success)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_line_definition_is_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn every_command_explains_itself() {
        for command in Cli::command().get_subcommands() {
            assert!(command.get_about().is_some(), "{}", command.get_name());
        }
    }
}
