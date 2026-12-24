use std::fs;
use std::path::Path;
use std::time::Instant;

use mayfly_os::home::Home;
use mayfly_os::host::{Host, accelerator, qemu};
use mayfly_os::release::{History, ImageStore, Rollback, TrustedKeys};
use mayfly_os::session::claim::Claim;
use mayfly_os::session::courier::{Courier, CourierPlan};
use mayfly_os::update::Curl;
use mayfly_os::vm::qemu::Execution;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::program::gone;
use crate::support::{Outcome, Tally};

const WHO_AM_I: &str = "https://check.torproject.org/api/ip";
const LIMIT: u64 = 64 * 1024 * 1024;

pub fn run(home: &Path, key: &Path, architecture: &str, addresses: &[&str]) -> Outcome<bool> {
    let home = Home::at(home.canonicalize()?);
    let keys = TrustedKeys::parse(&fs::read_to_string(key)?)?;
    let images = ImageStore::new(home.images(), architecture).verify(
        &keys,
        &History::at(home.history()),
        Rollback::Refuse,
    )?;
    let host = Host::CURRENT;
    let plan = CourierPlan {
        qemu: qemu::locate(host)?.path,
        execution: Execution::Accelerated(
            accelerator::detect(host.system).map_err(|missing| missing.reason)?,
        ),
        bridge: None,
    };
    let (claim, _) = Claim::take(&home)?;
    let started = Instant::now();
    let courier = Courier::open(&plan, &images, &claim, &mut |_, _| {})?;
    println!(
        "Gateway alone connected to the Tor network in {:.1} s",
        started.elapsed().as_secs_f64()
    );
    let folder = courier
        .proxy()
        .parent()
        .ok_or("the proxy has no folder")?
        .to_owned();
    let output = folder.join("download");
    let proxied = Curl::new(Some(courier.proxy()), false)?;
    let direct = Curl::new(None, false)?;

    proxied.fetch(WHO_AM_I, &output, LIMIT, &mut |_| {})?;
    let answer: Value = serde_json::from_slice(&fs::read(&output)?)?;
    let mut tally = Tally::default();
    tally.check(
        "the download leaves through a Tor exit relay",
        answer["IsTor"] == Value::Bool(true),
        "check.torproject.org says IsTor is true",
    );
    for address in addresses {
        let through_tor = fetch(&proxied, address, &output)?;
        let reference = fetch(&direct, address, &output)?;
        tally.check(
            "a file through the Tor network equals the same file downloaded directly",
            through_tor.hash == reference.hash,
            &format!(
                "{address}, {} bytes, {:.1} s through the Tor network, {:.1} s directly",
                through_tor.size, through_tor.seconds, reference.seconds
            ),
        );
    }
    drop(courier);
    drop(claim);
    let stopped = gone(&folder, std::time::Duration::from_secs(5))?;
    tally.check(
        "the gateway and its folder are gone afterwards",
        stopped.is_some() && !folder.exists(),
        &format!("{stopped:?}"),
    );
    Ok(tally.passed())
}

struct Fetched {
    hash: String,
    size: u64,
    seconds: f64,
}

fn fetch(curl: &Curl, address: &str, output: &Path) -> Outcome<Fetched> {
    fs::remove_file(output)?;
    let started = Instant::now();
    curl.fetch(address, output, LIMIT, &mut |_| {})?;
    let seconds = started.elapsed().as_secs_f64();
    let bytes = fs::read(output)?;
    Ok(Fetched {
        hash: Sha256::digest(&bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect(),
        size: bytes.len() as u64,
        seconds,
    })
}
