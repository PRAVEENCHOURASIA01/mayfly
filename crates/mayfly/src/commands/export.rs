use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::str::FromStr;

use age::pq::Recipient;
use age::secrecy::{ExposeSecret, SecretString};
use age::{Encryptor, Recipient as AnyRecipient};

use super::{CommandError, Outcome, size};
use crate::exit::Exit;
use crate::home::Home;
use crate::session::remote::{IncomingFile, Remote};

const SHORTEST_PASSPHRASE: usize = 10;

#[derive(Debug)]
pub struct Options {
    pub file: String,
    pub output: Option<PathBuf>,
    pub recipients: Vec<String>,
}

enum Lock {
    Passphrase(SecretString),
    Recipients(Vec<Recipient>),
}

pub fn run(options: &Options) -> Outcome {
    let home = Home::locate()?;
    let output = match &options.output {
        Some(output) => output.clone(),
        None => default_name(&options.file)?,
    };
    if output.exists() {
        return Err(failure(format!("{} already exists", output.display())));
    }
    let session = Remote::connect(&home)?;
    let lock = lock(&options.recipients)?;
    let mut incoming = session.export(&options.file)?;
    let draft = Draft::create(&output)?;
    let written = encrypt(&mut incoming, &draft.file, lock)?;
    draft.publish()?;
    println!(
        "Exported {} to {}, encrypted with age.",
        size(written),
        output.display()
    );
    Ok(Exit::Success)
}

fn failure(message: impl Into<String>) -> CommandError {
    CommandError::new(Exit::Failure, message)
}

fn default_name(file: &str) -> Result<PathBuf, CommandError> {
    file.rsplit('/')
        .next()
        .filter(|name| !name.is_empty() && !matches!(*name, "." | ".."))
        .filter(|name| !name.contains(['\\', ':']) && !name.chars().any(char::is_control))
        .map(|name| PathBuf::from(format!("{name}.age")))
        .ok_or_else(|| failure("choose a file name for this computer with --output"))
}

fn lock(recipients: &[String]) -> Result<Lock, CommandError> {
    if recipients.is_empty() {
        return passphrase().map(Lock::Passphrase);
    }
    recipients
        .iter()
        .map(|text| {
            Recipient::from_str(text)
                .map_err(|error| failure(format!("{text} is not an age recipient: {error}")))
        })
        .collect::<Result<_, _>>()
        .map(Lock::Recipients)
}

fn passphrase() -> Result<SecretString, CommandError> {
    let first = SecretString::from(rpassword::prompt_password("Passphrase for the file: ")?);
    if first.expose_secret().chars().count() < SHORTEST_PASSPHRASE {
        return Err(failure(format!(
            "use a passphrase of at least {SHORTEST_PASSPHRASE} characters"
        )));
    }
    let second = SecretString::from(rpassword::prompt_password("Type it again: ")?);
    if first.expose_secret() != second.expose_secret() {
        return Err(failure("the passphrases differ"));
    }
    Ok(first)
}

fn encrypt(incoming: &mut IncomingFile, output: &File, lock: Lock) -> Result<u64, CommandError> {
    let announced = incoming.size;
    let encryptor = match lock {
        Lock::Passphrase(passphrase) => Encryptor::with_user_passphrase(passphrase),
        Lock::Recipients(recipients) => {
            Encryptor::with_recipients(recipients.iter().map(|one| one as &dyn AnyRecipient))
                .map_err(|error| failure(error.to_string()))?
        }
    };
    let mut writer = encryptor.wrap_output(output)?;
    let written = io::copy(&mut incoming.take(announced + 1), &mut writer)?;
    writer.finish()?.flush()?;
    if written != announced {
        return Err(failure(format!(
            "the desktop announced {announced} bytes but sent {written}"
        )));
    }
    Ok(written)
}

struct Draft {
    file: File,
    path: PathBuf,
    output: PathBuf,
}

impl Draft {
    fn create(output: &Path) -> Result<Self, CommandError> {
        let mut name = output
            .file_name()
            .ok_or_else(|| failure("the output needs a file name"))?
            .to_owned();
        name.push(".part");
        let path = output.with_file_name(name);
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let file = options.open(&path).map_err(|error| {
            failure(format!("{} could not be created: {error}", path.display()))
        })?;
        Ok(Draft {
            file,
            path,
            output: output.to_owned(),
        })
    }

    fn publish(self) -> Result<(), CommandError> {
        self.file.sync_all()?;
        fs::hard_link(&self.path, &self.output)
            .or_else(|error| match error.kind() {
                io::ErrorKind::AlreadyExists => Err(error),
                _ => fs::rename(&self.path, &self.output),
            })
            .map_err(|error| {
                failure(format!(
                    "{} could not be written: {error}",
                    self.output.display()
                ))
            })
    }
}

impl Drop for Draft {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_file(&self.path)
            && error.kind() != io::ErrorKind::NotFound
        {
            eprintln!(
                "mayfly: {} could not be removed: {error}",
                self.path.display()
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_name_never_leaves_the_current_folder() {
        assert_eq!(
            default_name("Documents/notes.txt").unwrap(),
            Path::new("notes.txt.age")
        );
        for bad in ["", "Documents/", "a/..", "a\\b", "C:x", "a\u{1b}b"] {
            assert!(default_name(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_wrong_recipient_is_refused_before_anything_is_read() {
        assert!(lock(&["age1nonsense".to_owned()]).is_err());
    }
}
