use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::{CommandError, Outcome, confirm};
use crate::exit::Exit;
use crate::home::Home;
use crate::session::claim::Claim;

pub fn run(yes: bool, dry_run: bool) -> Outcome {
    let home = Home::locate()?;
    let installed = receipt(&home)?;
    let own = [
        home.images(),
        home.history(),
        home.bridge(),
        home.record(),
        home.receipt(),
        home.lock(),
    ];
    let present: Vec<PathBuf> = installed
        .into_iter()
        .chain(own)
        .filter(|path| fs::symlink_metadata(path).is_ok())
        .collect();
    if present.is_empty() {
        println!("Nothing to remove.");
        return Ok(Exit::Success);
    }
    println!("These files and folders will be removed:");
    for path in &present {
        println!("  {}", path.display());
    }
    println!("QEMU stays installed, because other programs may use it.");
    if dry_run {
        return Ok(Exit::Success);
    }
    if !yes && !confirm("Remove them?")? {
        return Err(CommandError::new(Exit::Failure, "nothing was removed"));
    }
    let (claim, _) = Claim::take(&home)?;
    drop(claim);
    for path in &present {
        remove(path)?;
    }
    match fs::remove_dir(home.root()) {
        Err(error) if error.kind() == io::ErrorKind::DirectoryNotEmpty => println!(
            "{} holds files Mayfly did not create, so it was kept.",
            home.root().display()
        ),
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
        _ => {}
    }
    println!("Mayfly has been removed.");
    Ok(Exit::Success)
}

fn receipt(home: &Home) -> Result<Vec<PathBuf>, CommandError> {
    match fs::read_to_string(home.receipt()) {
        Ok(text) => Ok(text
            .lines()
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .collect()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error.into()),
    }
}

fn remove(path: &Path) -> io::Result<()> {
    let outcome = match fs::symlink_metadata(path) {
        Ok(facts) if facts.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(error) => Err(error),
    };
    match outcome {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}
