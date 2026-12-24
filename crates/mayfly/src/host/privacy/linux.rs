use std::fs;
use std::path::{Path, PathBuf};

use super::Finding;
use crate::home::Home;

const DEPTH: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Protection {
    Encrypted,
    Plain,
    Unknown,
}

pub fn disk() -> Finding {
    let folder = Home::locate().map_or_else(|_| PathBuf::from("/"), |home| home.root().to_owned());
    match protection_of(&folder) {
        Protection::Encrypted => {
            Finding::Safe("the disk that holds your files is encrypted".to_owned())
        }
        Protection::Plain => {
            Finding::AtRisk("the disk that holds your files is not encrypted".to_owned())
        }
        Protection::Unknown => {
            Finding::Unknown("this file system does not say whether it is encrypted".to_owned())
        }
    }
}

pub fn swap() -> Finding {
    let Ok(table) = fs::read_to_string("/proc/swaps") else {
        return Finding::Unknown("/proc/swaps could not be read".to_owned());
    };
    let areas = swap_areas(&table);
    if areas.is_empty() {
        return Finding::Safe("no swap is in use".to_owned());
    }
    let mut unknown = false;
    for area in &areas {
        match area_protection(area) {
            Protection::Encrypted => {}
            Protection::Plain => {
                return Finding::AtRisk(format!("{} is not encrypted", area.display()));
            }
            Protection::Unknown => unknown = true,
        }
    }
    if unknown {
        Finding::Unknown("swap does not say whether it is encrypted".to_owned())
    } else {
        Finding::Safe("swap is encrypted or stays in memory".to_owned())
    }
}

fn swap_areas(table: &str) -> Vec<PathBuf> {
    table
        .lines()
        .skip(1)
        .filter_map(|line| line.split_whitespace().next())
        .map(PathBuf::from)
        .collect()
}

fn area_protection(area: &Path) -> Protection {
    let name = area.file_name().unwrap_or_default().to_string_lossy();
    if name.starts_with("zram") {
        Protection::Encrypted
    } else if area.starts_with("/dev") {
        device_protection(area)
    } else {
        protection_of(area)
    }
}

fn protection_of(path: &Path) -> Protection {
    let Some(existing) = path.ancestors().find_map(|path| path.canonicalize().ok()) else {
        return Protection::Unknown;
    };
    let Ok(mounts) = fs::read_to_string("/proc/self/mountinfo") else {
        return Protection::Unknown;
    };
    match source_of(&mounts, &existing) {
        Some(source) if source.starts_with("/dev") => device_protection(&source),
        _ => Protection::Unknown,
    }
}

fn source_of(mounts: &str, path: &Path) -> Option<PathBuf> {
    mounts
        .lines()
        .filter_map(|line| {
            let (before, after) = line.split_once(" - ")?;
            let point = before.split(' ').nth(4)?.replace("\\040", " ");
            let source = after.split(' ').nth(1)?.to_owned();
            path.starts_with(&point).then_some((point.len(), source))
        })
        .max_by_key(|(length, _)| *length)
        .map(|(_, source)| PathBuf::from(source))
}

fn device_protection(device: &Path) -> Protection {
    let Ok(real) = device.canonicalize() else {
        return Protection::Unknown;
    };
    let Some(name) = real.file_name().and_then(|name| name.to_str()) else {
        return Protection::Unknown;
    };
    layers_protection(Path::new("/sys/class/block"), name, DEPTH)
}

fn layers_protection(blocks: &Path, name: &str, depth: usize) -> Protection {
    let block = blocks.join(name);
    if !block.exists() || depth == 0 {
        return Protection::Unknown;
    }
    let is_encrypted =
        fs::read_to_string(block.join("dm/uuid")).is_ok_and(|uuid| uuid.starts_with("CRYPT-"));
    if is_encrypted {
        return Protection::Encrypted;
    }
    let below: Vec<_> = fs::read_dir(block.join("slaves"))
        .into_iter()
        .flatten()
        .map_while(Result::ok)
        .map(|entry| {
            let name = entry.file_name();
            layers_protection(blocks, &name.to_string_lossy(), depth - 1)
        })
        .collect();
    if !below.is_empty() && below.iter().all(|layer| *layer == Protection::Encrypted) {
        Protection::Encrypted
    } else if below.contains(&Protection::Unknown) {
        Protection::Unknown
    } else {
        Protection::Plain
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_closest_mount_wins() {
        let mounts = "21 1 8:2 / / rw,relatime shared:1 - ext4 /dev/sda2 rw\n\
             30 21 253:0 / /home rw,relatime shared:2 - ext4 /dev/mapper/home rw\n\
             31 21 0:30 / /run rw - tmpfs tmpfs rw";
        let source = |path: &str| source_of(mounts, Path::new(path));
        assert_eq!(source("/home/a/b"), Some("/dev/mapper/home".into()));
        assert_eq!(source("/homework"), Some("/dev/sda2".into()));
        assert_eq!(source("/run/x"), Some("tmpfs".into()));
    }

    #[test]
    fn swap_areas_are_listed_without_the_heading() {
        let table = "Filename\t\t\tType\t\tSize\n/dev/zram0 partition 1\n/swapfile file 2\n";
        assert_eq!(
            swap_areas(table),
            [PathBuf::from("/dev/zram0"), PathBuf::from("/swapfile")]
        );
        assert_eq!(
            area_protection(Path::new("/dev/zram0")),
            Protection::Encrypted
        );
    }

    #[test]
    fn encryption_is_found_below_a_volume_manager() {
        let root = std::env::temp_dir().join(format!("mf-blocks-{}", std::process::id()));
        for (name, below) in [("dm-1", Some("dm-0")), ("dm-0", None), ("sda1", None)] {
            fs::create_dir_all(root.join(name).join("dm")).unwrap();
            fs::create_dir_all(root.join(name).join("slaves")).unwrap();
            if let Some(below) = below {
                fs::create_dir(root.join(name).join("slaves").join(below)).unwrap();
            }
        }
        fs::write(root.join("dm-0/dm/uuid"), "CRYPT-LUKS2-x").unwrap();
        fs::write(root.join("dm-1/dm/uuid"), "LVM-x").unwrap();
        let judge = |name| layers_protection(&root, name, DEPTH);
        assert_eq!(judge("dm-1"), Protection::Encrypted);
        assert_eq!(judge("sda1"), Protection::Plain);
        assert_eq!(judge("gone"), Protection::Unknown);
        fs::remove_dir_all(&root).unwrap();
    }
}
