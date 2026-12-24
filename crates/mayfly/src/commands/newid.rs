use super::{CommandError, Outcome, confirm};
use crate::exit::Exit;
use crate::home::Home;
use crate::session::remote::Remote;

pub fn run(yes: bool) -> Outcome {
    let session = Remote::connect(&Home::locate()?)?;
    if !yes && !confirm("The desktop will be rebuilt, and unsaved work in it will be lost. Go on?")?
    {
        return Err(CommandError::new(Exit::Failure, "nothing was changed"));
    }
    eprintln!("Rebuilding the desktop with new circuits.");
    session.new_identity()?;
    println!("The new desktop is ready.");
    Ok(Exit::Success)
}
