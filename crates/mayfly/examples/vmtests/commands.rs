use std::fs;
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use mayfly_os::vm::Role;
use rustix::process::Signal;
use serde_json::Value;

use crate::program::{Finished, Program, Running, gone, machines};
use crate::signatures::flip_random_byte;
use crate::support::{Outcome, Tally};

const TOR_LIMIT: Duration = Duration::from_secs(360);
const BOOT_LIMIT: Duration = Duration::from_secs(40);
const CIRCUIT_LIMIT: Duration = Duration::from_secs(75);
const SHORT: Duration = Duration::from_secs(10);
const BURN_TARGET: Duration = Duration::from_secs(1);
const FILE_SIZE: u64 = 20_000_000;
const FLOOD: &str = "import struct
health = struct.pack('>BBI?QQQ', 1, 5, 25, True, 1, 2**64 - 1, 0)
port = open('/dev/virtio-ports/mayfly', 'wb', buffering=0)
while True:
    port.write(health * 1000)";
const FORGERY: &str = "import struct, time
tor = struct.pack('>BBIBB', 1, 2, 6, 100, 4) + b'Done'
port = open('/dev/virtio-ports/mayfly', 'wb', buffering=0)
port.write(tor)
time.sleep(60)";

pub fn run(home: &Path, key: &Path) -> Outcome<bool> {
    let program = Program::new(home, key)?;
    let mut tally = Tally::default();
    let work = program.home().join("work");
    fs::create_dir_all(&work)?;
    idle(&program, &mut tally)?;
    settings(&program, &work, &mut tally)?;
    refuse(&program, &mut tally)?;

    let mut session = program.up(&[])?;
    session.wait_for("Desktop: ready", BOOT_LIMIT)?;
    tally.check("the desktop starts", true, &last(&session));
    let ready = session.wait_for("Ready.", TOR_LIMIT)?;
    tally.check("the session is ready", true, &ready);

    let second = program.run(&["up", "--lite"])?;
    expect(&mut tally, "a second session is refused", &second, 5);
    let update = program.run(&["update", "--direct"])?;
    expect(
        &mut tally,
        "an update during a session is refused",
        &update,
        5,
    );
    let before = status_with_circuit(&program)?;
    check_status(&mut tally, &before);
    let probed = program.run(&["leaktest"])?;
    expect(&mut tally, "leaktest passes", &probed, 0);
    let passes = probed.out.lines().filter(|l| l.starts_with("PASS")).count();
    tally.check(
        "leaktest prints its evidence",
        passes == 28,
        &format!("{passes} lines"),
    );

    export(&program, &session, &work, &mut tally)?;
    renew(&program, &mut session, &before, &mut tally)?;
    leak(&program, session, &mut tally)?;
    fs::remove_dir_all(&work)?;
    uninstall(&program, &mut tally)?;
    Ok(tally.passed())
}

fn last(session: &Running) -> String {
    session.seen.last().cloned().unwrap_or_default()
}

fn expect(tally: &mut Tally, label: &str, finished: &Finished, code: i32) {
    tally.check(label, finished.code == Some(code), &finished.summary());
}

fn idle(program: &Program, tally: &mut Tally) -> Outcome<()> {
    for words in [
        &["status"][..],
        &["burn"],
        &["newid", "--yes"],
        &["leaktest"],
        &["export", "x", "-r", "age1pq1x"],
    ] {
        let finished = program.run(words)?;
        expect(
            tally,
            &format!("{} without a session", words[0]),
            &finished,
            4,
        );
    }
    expect(
        tally,
        "verify accepts the images",
        &program.run(&["verify"])?,
        0,
    );
    expect(tally, "wrong usage", &program.run(&["nonsense"])?, 2);
    Ok(())
}

fn settings(program: &Program, work: &Path, tally: &mut Tally) -> Outcome<()> {
    let shown = |program: &Program| -> Outcome<(String, u64)> {
        let shown: Value = serde_json::from_str(&program.run(&["bridge", "show", "--json"])?.out)?;
        let label = shown["bridge"].as_str().unwrap_or_default().to_owned();
        Ok((label, shown["lines"].as_u64().unwrap_or_default()))
    };
    let mut steps = vec![shown(program)?];
    program.run(&["bridge", "use", "obfs4"])?;
    steps.push(shown(program)?);
    let bad = program.tell(&["bridge", "add"], "obfs4 not-an-address cert=x\n")?;
    expect(tally, "a wrong bridge line is refused", &bad, 1);
    steps.push(shown(program)?);
    program.tell(
        &["bridge", "add"],
        "obfs4 198.51.100.7:443 0123456789012345678901234567890123456789 cert=a iat-mode=0\n",
    )?;
    steps.push(shown(program)?);
    program.run(&["bridge", "off"])?;
    steps.push(shown(program)?);
    let expected = [
        ("none", 0),
        ("obfs4", 0),
        ("obfs4", 0),
        ("custom", 1),
        ("none", 0),
    ];
    tally.check(
        "bridge remembers each choice",
        steps
            .iter()
            .map(|(label, lines)| (label.as_str(), *lines))
            .eq(expected),
        &format!("{steps:?}"),
    );

    for shell in ["bash", "zsh", "fish", "powershell"] {
        let made = program.run(&["completions", shell])?;
        let good = made.code == Some(0) && made.out.contains("leaktest");
        tally.check(
            &format!("completions for {shell}"),
            good,
            &format!("{} bytes", made.out.len()),
        );
    }
    let manual = work.join("man");
    fs::create_dir_all(&manual)?;
    let folder = manual.to_str().ok_or("a path is not text")?;
    let made = program.run(&["manual", folder])?;
    expect(tally, "manual pages are written", &made, 0);
    let pages = fs::read_dir(&manual)?.count();
    tally.check(
        "every command has a page",
        pages >= 14,
        &format!("{pages} pages"),
    );
    fs::remove_dir_all(&manual)?;
    Ok(())
}

fn uninstall(program: &Program, tally: &mut Tally) -> Outcome<()> {
    let mut session = program.up(&[])?;
    session.wait_for("Gateway: started", BOOT_LIMIT)?;
    let refused = program.run(&["uninstall", "--yes"])?;
    expect(tally, "uninstall waits for the session to end", &refused, 5);
    program.run(&["burn"])?;
    session.finish(SHORT)?;

    let own = program.home().join("note.txt");
    fs::write(&own, "mine")?;
    let rehearsed = program.run(&["uninstall", "--dry-run"])?;
    let images = program.home().join("images");
    tally.check(
        "uninstall --dry-run removes nothing",
        rehearsed.code == Some(0) && images.exists(),
        &rehearsed.summary(),
    );
    let declined = program.tell(&["uninstall"], "n\n")?;
    tally.check(
        "uninstall asks first",
        declined.code == Some(1) && images.exists(),
        &declined.summary(),
    );
    let removed = program.run(&["uninstall", "--yes"])?;
    let left: Vec<_> = fs::read_dir(program.home())?
        .map_while(Result::ok)
        .map(|entry| entry.file_name())
        .collect();
    tally.check(
        "uninstall keeps only files it did not create",
        removed.code == Some(0) && left == ["note.txt"],
        &format!("{left:?} left"),
    );
    fs::remove_file(own)?;
    program.run(&["uninstall", "--yes"])?;
    Ok(())
}

fn refuse(program: &Program, tally: &mut Tally) -> Outcome<()> {
    let images = program.home().join("images");
    for name in ["desktop.raw", "gateway.vmlinuz", "manifest.json"] {
        let path = images.join(name);
        let position = flip_random_byte(&path, None)?;
        let refused = program.up(&[])?.finish(SHORT)?;
        flip_random_byte(&path, Some(position))?;
        expect(
            tally,
            &format!("test 5, up with byte {position} of {name} changed"),
            &refused,
            6,
        );
    }
    let history = program.home().join("history");
    let before = fs::read_to_string(&history)?;
    let serial: u64 = before.trim().parse()?;
    fs::write(&history, (serial + 1).to_string())?;
    let older = program.up(&[])?.finish(SHORT)?;
    expect(tally, "test 5, up with an older release", &older, 6);
    let mut allowed = program.up(&["--allow-older-release"])?;
    let started = allowed.wait_for("Gateway: started", BOOT_LIMIT)?;
    program.run(&["burn"])?;
    allowed.finish(SHORT)?;
    tally.check("test 5, the explicit override works", true, &started);
    fs::write(&history, before)?;
    Ok(())
}

fn status(program: &Program) -> Outcome<Value> {
    let finished = program.run(&["status", "--json"])?;
    Ok(serde_json::from_str(&finished.out)?)
}

fn status_with_circuit(program: &Program) -> Outcome<Value> {
    let deadline = Instant::now() + CIRCUIT_LIMIT;
    loop {
        let status = status(program)?;
        let reported = relays(&status) == 3 && received(&status) > 0;
        if reported || Instant::now() > deadline {
            return Ok(status);
        }
        thread::sleep(Duration::from_millis(200));
    }
}

fn relays(status: &Value) -> usize {
    status["circuit"].as_array().map_or(0, Vec::len)
}

fn received(status: &Value) -> u64 {
    status["traffic"]["received"].as_u64().unwrap_or(0)
}

fn check_status(tally: &mut Tally, status: &Value) {
    let relays = relays(status);
    let good = status["stage"] == "ready"
        && status["gateway"]["ready"] == true
        && status["desktop"]["ready"] == true
        && status["tor"]["percent"] == 100
        && received(status) > 100_000
        && relays == 3;
    tally.check(
        "status shows a complete session",
        good,
        &format!(
            "{relays} relays, {} bytes received, stage {}, gateway ready {}, desktop ready {}, Tor {}%, {}",
            received(status),
            status["stage"],
            status["gateway"]["ready"],
            status["desktop"]["ready"],
            status["tor"]["percent"],
            status["memory_lock"]
        ),
    );
}

fn export(program: &Program, session: &Running, work: &Path, tally: &mut Tally) -> Outcome<()> {
    let mut desktop = session.console(Role::Desktop)?;
    let made = desktop.run(
        &format!(
            "cd /home/user && head -c {FILE_SIZE} /dev/urandom >report.bin && chown user: report.bin && mkdir folder && mkfifo pipe; sha256sum report.bin"
        ),
        SHORT,
    )?;
    let expected = made
        .iter()
        .find_map(|line| line.strip_suffix("  report.bin"))
        .ok_or("the desktop made no file")?
        .to_owned();

    let identity = work.join("identity");
    let plain = work.join("report.bin");
    let locked = work.join("report.bin.age");
    for old in [&identity, &plain, &locked] {
        fs::remove_file(old).ok();
    }
    checked(Command::new("age-keygen").arg("-o").arg(&identity))?;
    let recipient = checked(Command::new("age-keygen").arg("-y").arg(&identity))?;
    let output = locked.to_str().ok_or("a path is not text")?;
    let words = ["export", "report.bin", "-r", recipient.trim(), "-o", output];
    let exported = program.run(&words)?;
    expect(tally, "export writes an encrypted file", &exported, 0);
    checked(
        Command::new("age")
            .args(["-d", "-i"])
            .arg(&identity)
            .arg("-o")
            .arg(&plain)
            .arg(&locked),
    )?;
    let sum = checked(Command::new("shasum").args(["-a", "256"]).arg(&plain))?;
    tally.check(
        "the age program restores the same bytes",
        sum.starts_with(&expected),
        &format!(
            "{FILE_SIZE} bytes, {} ms to export",
            exported.took.as_millis()
        ),
    );
    expect(
        tally,
        "export never overwrites a file",
        &program.run(&words)?,
        1,
    );

    let other = work.join("other.age");
    let other = other.to_str().ok_or("a path is not text")?;
    for bad in ["missing", "folder", "pipe", "/dev/zero"] {
        let refused = program.run(&["export", bad, "-r", recipient.trim(), "-o", other])?;
        expect(tally, &format!("export of {bad} is refused"), &refused, 1);
    }
    let left: Vec<_> = fs::read_dir(work)?
        .map_while(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".part") || name.starts_with("other"))
        .collect();
    tally.check(
        "refused exports leave no file",
        left.is_empty(),
        &format!("{left:?}"),
    );
    Ok(())
}

fn checked(command: &mut Command) -> Outcome<String> {
    let output = command.output()?;
    if output.status.success() {
        Ok(String::from_utf8(output.stdout)?)
    } else {
        Err(format!("{command:?}: {}", String::from_utf8_lossy(&output.stderr)).into())
    }
}

fn renew(
    program: &Program,
    session: &mut Running,
    before: &Value,
    tally: &mut Tally,
) -> Outcome<()> {
    let folder = session.folder()?;
    let old = machines(&folder)?;
    let renewed = program.run(&["newid", "--yes"])?;
    expect(tally, "newid rebuilds the desktop", &renewed, 0);
    let new = machines(&folder)?;
    let same = |role: Role| {
        let id = |list: &[(u32, Role)]| list.iter().find(|entry| entry.1 == role).map(|e| e.0);
        id(&old) == id(&new)
    };
    tally.check(
        "only the desktop machine was replaced",
        old.len() == 2 && new.len() == 2 && same(Role::Gateway) && !same(Role::Desktop),
        &format!("{old:?} became {new:?} in {} ms", renewed.took.as_millis()),
    );
    let mut desktop = session.console(Role::Desktop)?;
    let files = desktop.run("ls -A /home/user | grep -c report.bin", SHORT)?;
    tally.check(
        "the old desktop's files are gone",
        files.iter().any(|line| line == "0"),
        &format!("{files:?}"),
    );
    let after = status_with_circuit(program)?;
    tally.check(
        "the circuits are new",
        relays(&after) == 3 && after["circuit"] != before["circuit"] && after["stage"] == "ready",
        &names(&after),
    );
    Ok(())
}

fn names(status: &Value) -> String {
    let relays = status["circuit"].as_array().cloned().unwrap_or_default();
    relays
        .iter()
        .filter_map(|relay| relay["country"].as_str())
        .collect::<Vec<_>>()
        .join(" > ")
}

fn leak(program: &Program, session: Running, tally: &mut Tally) -> Outcome<()> {
    let folder = session.folder()?;
    session
        .console(Role::Gateway)?
        .run("nft flush ruleset", SHORT)?;
    let probed = program.run(&["leaktest"])?;
    expect(
        tally,
        "leaktest notices a gateway without its firewall",
        &probed,
        7,
    );
    let ended = session.finish(SHORT)?;
    expect(tally, "a leak ends the session", &ended, 7);
    tally.check(
        "no machine is left",
        gone(&folder, SHORT)?.is_some() && !folder.exists(),
        "",
    );
    Ok(())
}

pub fn crashes(home: &Path, key: &Path) -> Outcome<bool> {
    let program = Program::new(home, key)?;
    let mut tally = Tally::default();
    type Act = fn(&Program, &mut Running) -> Outcome<()>;
    let cases: [(&str, Act, Option<i32>, &str); 9] = [
        (
            "burn is as fast while the desktop floods the channel",
            |program, session| {
                attack(session, FLOOD)?;
                let status = status(program)?;
                let burned = program.run(&["burn"])?;
                let desktop = &status["desktop"];
                let heard = desktop["reporting"] == true && desktop["memory_used_mib"].is_null();
                if heard && burned.code == Some(0) {
                    Ok(())
                } else {
                    Err(format!("{}, status {status}", burned.summary()).into())
                }
            },
            Some(0),
            "Burned.",
        ),
        (
            "a desktop that speaks for the gateway is called compromised",
            |program, session| {
                attack(session, FORGERY)?;
                session.wait_for("broke the channel rules", SHORT)?;
                let burned = program.run(&["burn"])?;
                if burned.code == Some(0) {
                    Ok(())
                } else {
                    Err(burned.summary().into())
                }
            },
            Some(0),
            "Treat it as compromised",
        ),
        (
            "Ctrl+C once warns, twice burns",
            |_, session| {
                session.signal(Signal::INT)?;
                session.wait_for("Unsaved work will be lost", SHORT)?;
                session.signal(Signal::INT)
            },
            Some(0),
            "Burned.",
        ),
        (
            "SIGTERM burns at once",
            |_, session| session.signal(Signal::TERM),
            Some(0),
            "Burned.",
        ),
        (
            "a closed terminal burns at once",
            |_, session| session.signal(Signal::HUP),
            Some(0),
            "Burned.",
        ),
        (
            "a gateway that dies ends the session",
            |_, session| kill(session, Role::Gateway),
            Some(1),
            "the gateway machine stopped",
        ),
        (
            "a desktop that closes ends the session",
            |_, session| kill(session, Role::Desktop),
            Some(0),
            "The desktop was closed",
        ),
        (
            "burn works when the supervisor hangs",
            |program, session| {
                session.signal(Signal::STOP)?;
                let burned = program.run(&["burn"])?;
                let left = machines(&session.folder()?)?;
                session.signal(Signal::CONT)?;
                if burned.code == Some(0) && left.is_empty() {
                    Ok(())
                } else {
                    Err(format!("{}, {left:?} left", burned.summary()).into())
                }
            },
            None,
            "",
        ),
        (
            "SIGKILL of the supervisor stops both machines",
            |_, session| session.signal(Signal::KILL),
            None,
            "",
        ),
    ];
    for (label, act, code, text) in cases {
        let mut session = program.up(&[])?;
        session.wait_for("Desktop: ready", BOOT_LIMIT)?;
        let folder = session.folder()?;
        let acted = act(&program, &mut session);
        let stopped = gone(&folder, SHORT)?;
        let ended = match session.finish(SHORT) {
            Ok(ended) => ended,
            Err(error) => {
                let first = acted
                    .err()
                    .map_or(String::new(), |acted| format!("{acted}; "));
                tally.check(label, false, &format!("{first}{error}"));
                continue;
            }
        };
        let good = acted.is_ok()
            && stopped.is_some_and(|took| took < BURN_TARGET)
            && (code.is_none() || ended.code == code)
            && ended.out.contains(text);
        let detail = match acted {
            Ok(()) => format!(
                "{}, machines gone {} ms later",
                ended.summary(),
                stopped.map_or(0, |took| took.as_millis())
            ),
            Err(error) => error.to_string(),
        };
        tally.check(label, good, &detail);
    }
    let mut session = program.up(&[])?;
    let notice = session.wait_for("did not end cleanly", SHORT);
    tally.check(
        "the next start removes what a killed session left",
        notice.is_ok(),
        &notice.unwrap_or_else(|error| error.to_string()),
    );
    thread::sleep(Duration::from_millis(300));
    let burned = program.run(&["burn"])?;
    expect(&mut tally, "burn works during the start", &burned, 0);
    session.finish(SHORT)?;
    Ok(tally.passed())
}

fn attack(session: &Running, script: &str) -> Outcome<()> {
    let mut desktop = session.console(Role::Desktop)?;
    desktop.install("/tmp/attack.py", script)?;
    desktop.run("systemctl stop mayfly-agent", SHORT)?;
    desktop.run("(python3 /tmp/attack.py >/tmp/attack.log 2>&1 &)", SHORT)?;
    thread::sleep(Duration::from_secs(1));
    let log = desktop.run("cat /tmp/attack.log", SHORT)?;
    if log.iter().any(|line| line.contains("Error")) {
        return Err(format!("the attack did not run: {log:?}").into());
    }
    Ok(())
}

fn kill(session: &Running, role: Role) -> Outcome<()> {
    let id = machines(&session.folder()?)?
        .into_iter()
        .find_map(|(id, found)| (found == role).then_some(id))
        .ok_or("that machine is not running")?;
    let id = rustix::process::Pid::from_raw(i32::try_from(id)?).ok_or("no process")?;
    rustix::process::kill_process(id, Signal::KILL)?;
    Ok(())
}
