use std::time::Instant;

use super::{CommandError, Outcome};
use crate::exit::Exit;
use crate::home::Home;
use crate::session::claim;
use crate::session::remote::{Remote, RemoteError};

pub fn run() -> Outcome {
    let home = Home::locate()?;
    let started = Instant::now();
    match Remote::connect(&home).and_then(Remote::burn) {
        Ok(()) => {}
        Err(RemoteError::NoSession) => return Err(RemoteError::NoSession.into()),
        Err(error) => {
            if !claim::stop_by_force(&home)? {
                if claim::running_folder(&home)?.is_none() {
                    return Err(RemoteError::NoSession.into());
                }
                return Err(CommandError::new(
                    Exit::Failure,
                    format!("{error}. No machine of this session was found running"),
                ));
            }
            eprintln!("mayfly: {error}. Its machines were killed directly.");
        }
    }
    println!("Burned in {} ms.", started.elapsed().as_millis());
    Ok(Exit::Success)
}
