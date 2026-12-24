use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use mayfly_os::release::{
    History, ImageStore, MANIFEST_NAME, ReleaseError, Rollback, SIGNATURE_NAME, SerialNumber,
    TrustedKeys, VerifiedMachine,
};
use mayfly_os::session::SessionDirectory;
use mayfly_os::vm::{Diagnostics, Hypervisor, Machine, MachineSpec, Network, Role, with_shell};

use crate::support::{Console, Outcome, Tally, backend, random_word, wait_for_socket};

const BOOT_LIMIT: Duration = Duration::from_secs(15);

pub fn run(folder: &Path, key: &Path, architecture: &str) -> Outcome<bool> {
    let keys = TrustedKeys::parse(&fs::read_to_string(key)?)?;
    let state = SessionDirectory::create()?;
    let history = History::at(state.path().join("newest"));
    let store = ImageStore::new(folder.to_owned(), architecture);
    let mut tally = Tally::default();

    let started = Instant::now();
    let images = store.verify(&keys, &history, Rollback::Refuse)?;
    tally.check(
        "control, a signed release is accepted",
        true,
        &format!(
            "release {} in {} ms",
            images.manifest().serial,
            started.elapsed().as_millis()
        ),
    );
    tally.check(
        "control, the verified gateway boots",
        boots(&images.gateway())?,
        "shell offered",
    );

    let mut files: Vec<String> = images.manifest().files().map(|f| f.name.clone()).collect();
    files.extend([MANIFEST_NAME.to_owned(), SIGNATURE_NAME.to_owned()]);
    for name in files {
        let path = folder.join(&name);
        let position = flip_random_byte(&path, None)?;
        let verdict = store.verify(&keys, &history, Rollback::Refuse);
        flip_random_byte(&path, Some(position))?;
        let detail = match &verdict {
            Ok(_) => "accepted".to_owned(),
            Err(error) => error.to_string(),
        };
        tally.check(
            &format!("test 5, byte {position} of {name} changed"),
            verdict.is_err(),
            &detail,
        );
    }
    tally.check(
        "control, the restored release is accepted again",
        store.verify(&keys, &history, Rollback::Refuse).is_ok(),
        "accepted",
    );

    let newer = SerialNumber(images.manifest().serial.0 + 1);
    history.accept(newer)?;
    let refused = store.verify(&keys, &history, Rollback::Refuse);
    tally.check(
        "test 5, an older release",
        matches!(refused, Err(ReleaseError::Older { .. })),
        &refused.map_or_else(|error| error.to_string(), |_| "accepted".to_owned()),
    );
    tally.check(
        "test 5, the same release with an explicit override",
        store.verify(&keys, &history, Rollback::AllowOnce).is_ok(),
        "accepted once",
    );

    let mut wrong = images.gateway();
    let last = wrong.command_line.as_bytes()["roothash=".len() + 63];
    let swapped = if last == b'0' { "1" } else { "0" };
    wrong
        .command_line
        .replace_range("roothash=".len() + 63.."roothash=".len() + 64, swapped);
    tally.check(
        "a machine started with a wrong root hash, without the host's check",
        !boots(&wrong)?,
        "never offered a shell",
    );
    Ok(tally.passed())
}

pub fn flip_random_byte(path: &Path, position: Option<u64>) -> Outcome<u64> {
    let mut file = OpenOptions::new().read(true).write(true).open(path)?;
    let position = position.unwrap_or(random_word() % file.metadata()?.len());
    let mut byte = [0u8];
    file.seek(SeekFrom::Start(position))?;
    file.read_exact(&mut byte)?;
    file.seek(SeekFrom::Start(position))?;
    file.write_all(&[byte[0] ^ 1])?;
    file.sync_all()?;
    Ok(position)
}

fn boots(files: &VerifiedMachine) -> Outcome<bool> {
    let directory = SessionDirectory::create()?;
    let console_path = directory.path().join("console.sock");
    let mut machine: Box<dyn Machine> = backend()?.start(&MachineSpec {
        network: Network::Gateway {
            link: directory.link(),
        },
        memory_mib: 512,
        cpus: 2,
        kernel: files.kernel.clone(),
        initrd: files.initrd.clone(),
        command_line: with_shell(&files.command_line),
        root_image: Some(files.image.clone()),
        bridges: None,
        screen: None,
        channel: None,
        lock_memory: false,
        diagnostics: Diagnostics {
            console: Some(console_path.clone()),
            start_without_console: false,
            control: None,
            uplink_capture: None,
        },
    })?;
    wait_for_socket(&console_path, machine.as_mut())?;
    let mut console = Console::open(Role::Gateway, &console_path)?;
    let ready = console.wait_until_ready(BOOT_LIMIT).is_ok();
    machine.kill()?;
    Ok(ready)
}
