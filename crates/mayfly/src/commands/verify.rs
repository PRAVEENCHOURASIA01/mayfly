use std::time::Instant;

use serde::Serialize;

use super::{Outcome, print_json, size, trusted_keys};
use crate::exit::Exit;
use crate::home::Home;
use crate::release::{History, ImageStore, Rollback};
use crate::session::architecture;

#[derive(Debug, Serialize)]
struct Report<'a> {
    program_version: &'static str,
    verified: bool,
    version: &'a str,
    serial: u64,
    architecture: &'a str,
    tor_browser: &'a str,
    files: Vec<File<'a>>,
    took_ms: u128,
}

#[derive(Debug, Serialize)]
struct File<'a> {
    name: &'a str,
    size: u64,
    sha256: &'a str,
}

pub fn run(json: bool, older: bool) -> Outcome {
    let home = Home::locate()?;
    let rollback = if older {
        Rollback::AllowOnce
    } else {
        Rollback::Refuse
    };
    let started = Instant::now();
    let images = ImageStore::new(home.images(), architecture()).verify(
        &trusted_keys()?,
        &History::at(home.history()),
        rollback,
    )?;
    let manifest = images.manifest();
    let report = Report {
        program_version: env!("CARGO_PKG_VERSION"),
        verified: true,
        version: &manifest.version,
        serial: manifest.serial.0,
        architecture: &manifest.architecture,
        tor_browser: &manifest.tor_browser,
        files: manifest
            .files()
            .map(|file| File {
                name: &file.name,
                size: file.size,
                sha256: &file.sha256,
            })
            .collect(),
        took_ms: started.elapsed().as_millis(),
    };
    if json {
        print_json(&report)?;
        return Ok(Exit::Success);
    }
    for file in &report.files {
        println!("PASS  {}  {}  {}", file.sha256, file.name, size(file.size));
    }
    println!(
        "Release {} ({}) for {} with Tor Browser {} is signed by a trusted key and complete. Checked in {} ms.",
        report.version, report.serial, report.architecture, report.tor_browser, report.took_ms
    );
    Ok(Exit::Success)
}
