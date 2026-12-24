use std::fs;
use std::io::{self, IsTerminal, Read, Write};
use std::path::Path;

use clap::{Subcommand, ValueEnum};
use mayfly_channel::bridges;
use serde::Serialize;

use super::{CommandError, Outcome, print_json};
use crate::exit::Exit;
use crate::home::Home;
use crate::session::Bridge;

const LARGEST_INPUT: u64 = 64 * 1024;
const BUILT_IN: &str = "built-in ";
const PROMISE: &str =
    "A bridge makes it harder to see that you use the Tor network. It does not guarantee it.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Choice {
    #[value(help = "Connect to the Tor network directly")]
    None,
    #[value(help = "Built-in obfs4 bridges, which make traffic look random")]
    Obfs4,
    #[value(help = "Built-in Snowflake bridges, which look like video calls")]
    Snowflake,
    #[value(help = "Built-in meek bridge, which looks like a large cloud service and is slow")]
    Meek,
    #[value(help = "The bridge lines saved with `mayfly bridge add`")]
    Custom,
}

#[derive(Debug, Subcommand)]
pub enum Action {
    #[command(about = "Show which bridges new sessions use")]
    Show {
        #[arg(long, help = "Print as JSON")]
        json: bool,
    },
    #[command(about = "Use built-in bridges in new sessions")]
    Use {
        #[arg(value_enum)]
        choice: Choice,
    },
    #[command(about = "Read bridge lines from the keyboard or a pipe and use them in new sessions")]
    Add,
    #[command(about = "Forget the saved bridges and connect directly")]
    Off,
}

#[derive(Debug, Serialize)]
struct Report {
    bridge: String,
    lines: usize,
}

pub fn run(action: Option<Action>) -> Outcome {
    let home = Home::locate()?;
    match action.unwrap_or(Action::Show { json: false }) {
        Action::Show { json } => show(&home, json)?,
        Action::Use { choice } => choose(&home, choice)?,
        Action::Add => add(&home)?,
        Action::Off => forget(&home)?,
    }
    Ok(Exit::Success)
}

pub fn resolve(home: &Home, choice: Option<Choice>) -> Result<Option<Bridge>, CommandError> {
    let saved = read(&home.bridge())?;
    match choice {
        None => Ok(saved),
        Some(Choice::None) => Ok(None),
        Some(Choice::Custom) => saved
            .filter(|bridge| !bridge.credential.starts_with(BUILT_IN))
            .map(Some)
            .ok_or_else(|| {
                CommandError::new(
                    Exit::Failure,
                    "no bridge lines are saved. Add them with `mayfly bridge add`",
                )
            }),
        Some(built_in) => Ok(credential(built_in).map(|(label, credential)| Bridge {
            label: label.to_owned(),
            credential,
        })),
    }
}

fn credential(choice: Choice) -> Option<(&'static str, String)> {
    let name = match choice {
        Choice::Obfs4 => "obfs4",
        Choice::Snowflake => "snowflake",
        Choice::Meek => "meek",
        Choice::None | Choice::Custom => return None,
    };
    Some((name, format!("{BUILT_IN}{name}")))
}

fn show(home: &Home, json: bool) -> Result<(), CommandError> {
    let saved = read(&home.bridge())?;
    let report = Report {
        bridge: saved
            .as_ref()
            .map_or("none", |bridge| &bridge.label)
            .to_owned(),
        lines: saved
            .as_ref()
            .filter(|bridge| !bridge.credential.starts_with(BUILT_IN))
            .map_or(0, |bridge| bridge.credential.lines().count()),
    };
    if json {
        print_json(&report)?;
    } else if saved.is_none() {
        println!("New sessions connect to the Tor network directly.");
    } else {
        println!("New sessions use {} bridges. {PROMISE}", report.bridge);
    }
    Ok(())
}

fn choose(home: &Home, choice: Choice) -> Result<(), CommandError> {
    let Some((label, credential)) = credential(choice) else {
        return if choice == Choice::None {
            forget(home)
        } else {
            Err(CommandError::new(
                Exit::Failure,
                "add your own lines with `mayfly bridge add`",
            ))
        };
    };
    save(home, &credential)?;
    println!("New sessions use the built-in {label} bridges. {PROMISE}");
    Ok(())
}

fn add(home: &Home) -> Result<(), CommandError> {
    if io::stdin().is_terminal() {
        eprintln!("Paste one bridge line per line, then press Ctrl+D on an empty line.");
    }
    let mut text = String::new();
    io::stdin().take(LARGEST_INPUT).read_to_string(&mut text)?;
    let lines = bridges::parse(&text)
        .map_err(|error| CommandError::new(Exit::Failure, error.to_string()))?;
    let credential = lines
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    save(home, &credential)?;
    println!("Saved {} bridge lines. {PROMISE}", lines.len());
    Ok(())
}

fn forget(home: &Home) -> Result<(), CommandError> {
    match fs::remove_file(home.bridge()) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
        _ => println!("New sessions connect to the Tor network directly."),
    }
    Ok(())
}

fn save(home: &Home, credential: &str) -> Result<(), CommandError> {
    home.create()?;
    let draft = home.bridge().with_extension("new");
    let mut file = fs::File::create(&draft)?;
    writeln!(file, "{credential}")?;
    file.sync_all()?;
    fs::rename(&draft, home.bridge())?;
    Ok(())
}

fn read(path: &Path) -> Result<Option<Bridge>, CommandError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text.trim().to_owned(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let damaged = |reason: String| {
        CommandError::new(
            Exit::Failure,
            format!("{} is damaged: {reason}", path.display()),
        )
    };
    let label = match text.strip_prefix(BUILT_IN) {
        Some(name) => ["obfs4", "snowflake", "meek"]
            .into_iter()
            .find(|known| *known == name)
            .ok_or_else(|| damaged(format!("{name} is not a built-in bridge")))?,
        None => {
            bridges::parse(&text).map_err(|error| damaged(error.to_string()))?;
            "custom"
        }
    };
    Ok(Some(Bridge {
        label: label.to_owned(),
        credential: text,
    }))
}
