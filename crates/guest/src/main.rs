mod prepare;

#[cfg(target_os = "linux")]
mod agent;
#[cfg(any(target_os = "linux", all(unix, test)))]
#[cfg_attr(not(target_os = "linux"), allow(dead_code, unused_imports))]
mod tor;

use std::env;
use std::error::Error;
use std::process::ExitCode;

fn main() -> ExitCode {
    let words: Vec<String> = env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let outcome = match words[..] {
        ["prepare-tor"] => prepare::run(),
        ["serve", role] => serve(role),
        _ => {
            eprintln!("usage: mayfly-guest prepare-tor | serve gateway | serve desktop");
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

#[cfg(target_os = "linux")]
fn serve(role: &str) -> Result<(), Box<dyn Error>> {
    match role {
        "gateway" => agent::gateway::run(),
        "desktop" => agent::desktop::run(),
        _ => Err("the role is neither gateway nor desktop".into()),
    }
}

#[cfg(not(target_os = "linux"))]
fn serve(_role: &str) -> Result<(), Box<dyn Error>> {
    Err("the agent runs only inside a Mayfly machine".into())
}
