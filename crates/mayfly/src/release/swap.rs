use std::fs;
use std::io;
use std::path::Path;

use crate::home::Home;

pub fn install(home: &Home) -> io::Result<()> {
    let (images, previous) = (home.images(), home.previous());
    remove_folder(&previous)?;
    match fs::rename(&images, &previous) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    fs::rename(home.incoming(), &images)?;
    remove_folder(&previous)
}

pub fn recover(home: &Home) -> io::Result<()> {
    let (images, previous) = (home.images(), home.previous());
    if previous.exists() && !images.exists() {
        return fs::rename(previous, images);
    }
    remove_folder(&previous)
}

fn remove_folder(path: &Path) -> io::Result<()> {
    match fs::remove_dir_all(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::SessionDirectory;

    fn mark(folder: &Path, text: &str) {
        fs::create_dir_all(folder).unwrap();
        fs::write(folder.join("mark"), text).unwrap();
    }

    fn installed(home: &Home) -> String {
        fs::read_to_string(home.images().join("mark")).unwrap()
    }

    #[test]
    fn new_images_replace_the_old_ones() {
        let folder = SessionDirectory::create().unwrap();
        let home = Home::at(folder.path().join("home"));
        mark(&home.incoming(), "first");
        install(&home).unwrap();
        assert_eq!(installed(&home), "first");
        mark(&home.incoming(), "second");
        install(&home).unwrap();
        assert_eq!(installed(&home), "second");
        assert!(!home.previous().exists());
        assert!(!home.incoming().exists());
    }

    #[test]
    fn an_interrupted_swap_is_repaired() {
        let folder = SessionDirectory::create().unwrap();
        let home = Home::at(folder.path().join("home"));
        mark(&home.previous(), "old");
        recover(&home).unwrap();
        assert_eq!(installed(&home), "old");
        mark(&home.previous(), "older");
        recover(&home).unwrap();
        assert_eq!(installed(&home), "old");
        assert!(!home.previous().exists());
    }
}
