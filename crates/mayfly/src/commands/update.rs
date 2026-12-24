use std::env;
use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;
use std::time::Instant;

use serde::Serialize;

use super::{CommandError, Outcome, bridge, print_json, size, trusted_keys};
use crate::exit::Exit;
use crate::home::Home;
use crate::host::{Host, accelerator, qemu};
use crate::release::{FileEntry, History, ImageStore, ReleaseError, Rollback, SerialNumber};
use crate::session::architecture;
use crate::session::claim::Claim;
use crate::session::courier::{Courier, CourierPlan};
use crate::update::{Curl, RELEASES, Replacement, TARGET, UpdateError, Updater, replace_program};
use crate::vm::qemu::Execution;

const STEP: u64 = 10;

#[derive(Debug)]
pub struct Options {
    pub direct: bool,
    pub check: bool,
    pub json: bool,
    pub bridge: Option<bridge::Choice>,
    pub allow_emulation: bool,
}

#[derive(Debug, Serialize)]
struct Report {
    installed: Option<SerialNumber>,
    newest: SerialNumber,
    newest_version: String,
    tor_browser: String,
    images_current: bool,
    program_current: bool,
    through_tor: bool,
}

impl From<UpdateError> for CommandError {
    fn from(error: UpdateError) -> Self {
        match error {
            UpdateError::Release(error) => error.into(),
            other => CommandError::new(Exit::Failure, other.to_string()),
        }
    }
}

pub fn run(options: &Options) -> Outcome {
    let home = Home::locate()?;
    let keys = trusted_keys()?;
    let (claim, _) = Claim::take(&home)?;
    let installed = ImageStore::new(home.images(), architecture())
        .signed_manifest(&keys)
        .ok()
        .map(|manifest| manifest.serial);
    let courier = if options.direct {
        eprintln!("Downloading without the Tor network. Your network can see that you use Mayfly.");
        None
    } else {
        Some(open_courier(options, &home, &claim)?)
    };
    let (releases, plain_http) = source();
    let updater = Updater {
        home: &home,
        keys: &keys,
        curl: Curl::new(courier.as_ref().map(Courier::proxy), plain_http)?,
        releases,
        architecture: architecture(),
    };
    let offer = updater.look()?;
    let manifest = &offer.manifest;
    let program = Program::find(&home, manifest.programs.get(TARGET))?;
    let report = Report {
        installed,
        newest: manifest.serial,
        newest_version: manifest.version.clone(),
        tor_browser: manifest.tor_browser.clone(),
        images_current: offer.installed,
        program_current: matches!(program, Program::Current),
        through_tor: courier.is_some(),
    };
    if options.check {
        updater.discard()?;
        if options.json {
            print_json(&report)?;
        } else {
            describe(&report);
        }
        return Ok(Exit::Success);
    }
    let mut progress = Progress::default();
    let download = match &program {
        Program::Replace { file, .. } => {
            Some(
                updater.download_program(manifest, file, &mut |name, done, all| {
                    progress.show(name, done, all);
                })?,
            )
        }
        Program::Current | Program::Elsewhere(_) => None,
    };
    if offer.installed {
        updater.discard()?;
    } else {
        updater.download_images(manifest, &mut |name, done, all| {
            progress.show(name, done, all);
        })?;
        updater.install_images()?;
        History::at(home.history()).accept(manifest.serial)?;
        println!(
            "Images {} ({}) with Tor Browser {} are verified and installed.",
            manifest.version, manifest.serial, manifest.tor_browser
        );
    }
    drop(courier);
    match (program, download) {
        (Program::Replace { path, .. }, Some(new)) => {
            replace_program(&new, &path)?;
            println!("The program {} was replaced.", path.display());
        }
        (Program::Elsewhere(path), _) => println!(
            "{} was not installed by the Mayfly installer. Update it the way you installed it.",
            path.display()
        ),
        _ if offer.installed => println!(
            "Release {} ({}) is already installed.",
            manifest.version, manifest.serial
        ),
        _ => {}
    }
    Ok(Exit::Success)
}

enum Program<'a> {
    Current,
    Replace { path: PathBuf, file: &'a FileEntry },
    Elsewhere(PathBuf),
}

impl<'a> Program<'a> {
    fn find(home: &Home, file: Option<&'a FileEntry>) -> Result<Self, io::Error> {
        let Some(file) = file else {
            return Ok(Program::Elsewhere(env::current_exe()?));
        };
        let found = Replacement::find(home)?;
        let path = match &found {
            Replacement::Own(path) | Replacement::ManagedElsewhere(path) => path.clone(),
        };
        if file.check(&path).is_ok() {
            return Ok(Program::Current);
        }
        Ok(match found {
            Replacement::Own(path) => Program::Replace { path, file },
            Replacement::ManagedElsewhere(path) => Program::Elsewhere(path),
        })
    }
}

fn describe(report: &Report) {
    match report.installed {
        Some(serial) => println!("Installed images: release {serial}."),
        None => println!("No images are installed."),
    }
    println!(
        "Newest release: {} ({}) with Tor Browser {}.",
        report.newest_version, report.newest, report.tor_browser
    );
    println!(
        "{}",
        if report.images_current {
            "The images are up to date."
        } else {
            "Run `mayfly update` to install it."
        }
    );
}

fn open_courier(options: &Options, home: &Home, claim: &Claim) -> Result<Courier, CommandError> {
    let not_ready = |message: String| CommandError::new(Exit::HostNotReady, message);
    let images = ImageStore::new(home.images(), architecture())
        .verify(
            &trusted_keys()?,
            &History::at(home.history()),
            Rollback::Refuse,
        )
        .map_err(|error| match error {
            ReleaseError::Missing(_) => not_ready(
                "no images are installed yet, so there is no gateway to download through. \
                 `mayfly update --direct` downloads them without the Tor network, and your network can see that"
                    .to_owned(),
            ),
            other => other.into(),
        })?;
    let host = Host::CURRENT;
    let program = qemu::locate(host).map_err(|error| not_ready(error.to_string()))?;
    let execution = match accelerator::detect(host.system) {
        Ok(found) => Execution::Accelerated(found),
        Err(_) if options.allow_emulation => Execution::Emulated,
        Err(missing) => {
            return Err(not_ready(format!("{}. {}", missing.reason, missing.remedy)));
        }
    };
    let plan = CourierPlan {
        qemu: program.path,
        execution,
        bridge: bridge::resolve(home, options.bridge)?,
    };
    let started = Instant::now();
    let mut last = None;
    let courier = Courier::open(&plan, &images, claim, &mut |percent, summary| {
        if last != Some(percent) {
            last = Some(percent);
            eprintln!("Tor {percent}%  {summary}");
        }
    })?;
    eprintln!(
        "The gateway reached the Tor network in {} s.",
        started.elapsed().as_secs()
    );
    Ok(courier)
}

#[derive(Debug, Default)]
struct Progress {
    shown: Option<(String, u64)>,
}

impl Progress {
    fn show(&mut self, name: &str, done: u64, all: u64) {
        let percent = done.saturating_mul(100).checked_div(all).unwrap_or(100);
        let live = io::stderr().is_terminal();
        let step = if live { percent } else { percent / STEP * STEP };
        let now = (name.to_owned(), step);
        if self.shown.as_ref() == Some(&now) {
            return;
        }
        let line = format!("{name}  {step}%  {} of {}", size(done), size(all));
        let mut err = io::stderr().lock();
        let written = if live {
            let end = if done >= all { "\n" } else { "" };
            write!(err, "\r\x1b[K{line}{end}")
        } else {
            writeln!(err, "{line}")
        };
        written.and_then(|()| err.flush()).ok();
        self.shown = Some(now);
    }
}

#[cfg(feature = "diagnostics")]
fn source() -> (String, bool) {
    match env::var("MAYFLY_TEST_RELEASES") {
        Ok(address) => (address, true),
        Err(_) => (RELEASES.to_owned(), false),
    }
}

#[cfg(not(feature = "diagnostics"))]
fn source() -> (String, bool) {
    (RELEASES.to_owned(), false)
}
