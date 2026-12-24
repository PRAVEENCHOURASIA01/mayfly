use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::UpdateError;
use crate::home::Home;

pub const TARGET: &str = if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
    "aarch64-apple-darwin"
} else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
    "aarch64-unknown-linux-musl"
} else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
    "x86_64-unknown-linux-musl"
} else if cfg!(all(windows, target_arch = "x86_64")) {
    "x86_64-pc-windows-msvc"
} else {
    "unsupported"
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Replacement {
    Own(PathBuf),
    ManagedElsewhere(PathBuf),
}

impl Replacement {
    pub fn find(home: &Home) -> io::Result<Self> {
        let program = env::current_exe()?.canonicalize()?;
        let listed = home.installed()?.into_iter().any(|path| {
            path.canonicalize()
                .is_ok_and(|installed| installed == program)
        });
        Ok(if listed {
            Replacement::Own(program)
        } else {
            Replacement::ManagedElsewhere(program)
        })
    }
}

pub fn replace_program(new: &Path, program: &Path) -> Result<(), UpdateError> {
    let failed = |source| UpdateError::file(program, source);
    let draft = program.with_extension("new");
    fs::copy(new, &draft).map_err(failed)?;
    make_runnable(&draft).map_err(failed)?;
    swap(&draft, program).map_err(failed)?;
    fs::remove_file(new).map_err(|source| UpdateError::file(new, source))
}

#[cfg(unix)]
fn make_runnable(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
}

#[cfg(windows)]
fn make_runnable(_path: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(unix)]
fn swap(draft: &Path, program: &Path) -> io::Result<()> {
    fs::rename(draft, program)
}

#[cfg(windows)]
fn swap(draft: &Path, program: &Path) -> io::Result<()> {
    let retired = program.with_extension("old");
    match fs::remove_file(&retired) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    fs::rename(program, &retired)?;
    fs::rename(draft, program).inspect_err(|_| {
        if let Err(error) = fs::rename(&retired, program) {
            eprintln!(
                "mayfly: {} could not be restored: {error}",
                program.display()
            );
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::SessionDirectory;

    #[test]
    fn a_program_is_replaced_in_one_step() {
        let folder = SessionDirectory::create().unwrap();
        let program = folder.path().join("mayfly");
        let new = folder.path().join("download");
        fs::write(&program, "old").unwrap();
        fs::write(&new, "new").unwrap();
        replace_program(&new, &program).unwrap();
        assert_eq!(fs::read_to_string(&program).unwrap(), "new");
        assert!(!new.exists());
        assert!(!program.with_extension("new").exists());
    }

    #[test]
    fn a_program_that_no_installer_listed_is_left_alone() {
        let folder = SessionDirectory::create().unwrap();
        let home = Home::at(folder.path().join("home"));
        home.create().unwrap();
        assert!(matches!(
            Replacement::find(&home).unwrap(),
            Replacement::ManagedElsewhere(_)
        ));
        let own = env::current_exe().unwrap();
        fs::write(home.receipt(), format!("{}\n", own.display())).unwrap();
        assert!(matches!(
            Replacement::find(&home).unwrap(),
            Replacement::Own(_)
        ));
    }
}
