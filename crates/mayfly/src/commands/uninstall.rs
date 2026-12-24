use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::{CommandError, Outcome, confirm};
use crate::exit::Exit;
use crate::home::Home;
use crate::session::claim::Claim;

pub fn run(yes: bool, dry_run: bool) -> Outcome {
    let home = Home::locate()?;
    let installed = home.installed()?;
    let own = [
        home.images(),
        home.incoming(),
        home.previous(),
        home.incoming_program(),
        home.history(),
        home.bridge(),
        home.theme(),
        home.record(),
        home.receipt(),
        home.lock(),
    ];
    let present: Vec<PathBuf> = installed
        .into_iter()
        .flat_map(with_retired)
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
    let running = env::current_exe()?;
    for path in &present {
        if cfg!(windows) && is_same(path, &running) {
            remove_after_exit(path)?;
        } else {
            remove(path)?;
        }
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

fn with_retired(path: PathBuf) -> Vec<PathBuf> {
    if cfg!(windows) {
        vec![path.with_extension("old"), path]
    } else {
        vec![path]
    }
}

fn is_same(path: &Path, running: &Path) -> bool {
    matches!((path.canonicalize(), running.canonicalize()), (Ok(one), Ok(other)) if one == other)
}

#[cfg(not(windows))]
fn remove_after_exit(path: &Path) -> io::Result<()> {
    remove(path)
}

#[cfg(windows)]
fn remove_after_exit(program: &Path) -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    use std::process::{self, Command, Stdio};

    use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

    let root = env::var_os("SystemRoot").ok_or(io::ErrorKind::NotFound)?;
    let shell = Path::new(&root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    Command::new(shell)
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(include_str!("leave.ps1"))
        .env("MAYFLY_PROCESS", process::id().to_string())
        .env("MAYFLY_PROGRAM", program)
        .current_dir(&root)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok(())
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
