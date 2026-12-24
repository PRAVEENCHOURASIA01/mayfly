use std::env;
use std::error::Error;
use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use mayfly_os::host::{Host, accelerator, qemu};
use mayfly_os::vm::qemu::{Execution, QemuBackend};
use mayfly_os::vm::{Machine, Role};

const PROMPT: &[u8] = b"root@localhost:/# ";
const START_LIMIT: Duration = Duration::from_secs(60);
const UNREMARKABLE: Duration = Duration::from_secs(1);

pub type Outcome<T> = Result<T, Box<dyn Error>>;

pub fn backend() -> Outcome<QemuBackend> {
    let host = Host::CURRENT;
    let program = qemu::locate(host)?;
    let accelerator = accelerator::detect(host.system).map_err(|missing| missing.reason)?;
    Ok(QemuBackend::new(
        program.path,
        host,
        Execution::Accelerated(accelerator),
    )?)
}

pub fn wait_for_socket(path: &Path, machine: &mut dyn Machine) -> Outcome<()> {
    let started = Instant::now();
    while !path.exists() {
        if !machine.is_running()? {
            return Err(format!("the {} machine stopped early", machine.role()).into());
        }
        if started.elapsed() > START_LIMIT {
            return Err(format!("{} did not appear", path.display()).into());
        }
        thread::sleep(Duration::from_millis(5));
    }
    if started.elapsed() > UNREMARKABLE {
        println!(
            "INFO  the {} machine needed {:.1} s before it opened {}",
            machine.role(),
            started.elapsed().as_secs_f64(),
            path.file_name().unwrap_or_default().display()
        );
    }
    Ok(())
}

#[derive(Debug)]
pub struct Console {
    role: Role,
    input: UnixStream,
    lines: Receiver<String>,
    ready: Arc<AtomicBool>,
    stuck: Arc<AtomicBool>,
}

impl Console {
    pub fn open(role: Role, path: &Path) -> io::Result<Self> {
        let input = UnixStream::connect(path)?;
        let output = input.try_clone()?;
        let (sender, lines) = mpsc::channel();
        let ready = Arc::new(AtomicBool::new(false));
        let shell_ready = Arc::clone(&ready);
        let stuck = Arc::new(AtomicBool::new(false));
        let boot_stuck = Arc::clone(&stuck);
        let trace = env::var_os("VMTESTS_TRACE").is_some();
        thread::spawn(move || {
            let mut pending = Vec::new();
            for byte in io::BufReader::new(output).bytes().map_while(Result::ok) {
                if byte == b'\n' {
                    let line = String::from_utf8_lossy(&pending).trim().to_owned();
                    pending.clear();
                    if line.starts_with("You are in emergency mode") {
                        boot_stuck.store(true, Ordering::Release);
                    }
                    if trace {
                        eprintln!("[{role}] {line:?}");
                    }
                    if sender.send(line).is_err() {
                        return;
                    }
                } else {
                    pending.push(byte);
                    if pending.ends_with(PROMPT) {
                        shell_ready.store(true, Ordering::Release);
                    }
                }
            }
        });
        Ok(Console {
            role,
            input,
            lines,
            ready,
            stuck,
        })
    }

    pub fn next_line(&self, deadline: Instant) -> Option<String> {
        let left = deadline.saturating_duration_since(Instant::now());
        self.lines.recv_timeout(left).ok()
    }

    pub fn wait_for(&self, wanted: &str, limit: Duration) -> Outcome<String> {
        let deadline = Instant::now() + limit;
        let mut recent = Vec::new();
        while let Some(line) = self.next_line(deadline) {
            if line.contains(wanted) {
                return Ok(line);
            }
            recent.push(line);
        }
        let tail = recent
            .split_off(recent.len().saturating_sub(15))
            .join("\n  ");
        Err(format!(
            "the {} never printed {wanted:?}. Last lines:\n  {tail}",
            self.role
        )
        .into())
    }

    pub fn wait_until_ready(&mut self, limit: Duration) -> Outcome<()> {
        let deadline = Instant::now() + limit;
        let mut asked = Instant::now();
        while !self.ready.load(Ordering::Acquire) {
            if Instant::now() > deadline {
                return Err(format!("the {} never offered a shell", self.role).into());
            }
            if self.stuck.load(Ordering::Acquire) {
                return Err(format!("the {} stopped during boot", self.role).into());
            }
            if asked.elapsed() > Duration::from_secs(1) {
                asked = Instant::now();
                self.input.write_all(b"\n")?;
            }
            thread::sleep(Duration::from_millis(20));
        }
        self.run("exec sh", Duration::from_millis(500)).ok();
        self.run("PS1='' PS2=''; stty -echo", Duration::from_secs(5))?;
        Ok(())
    }

    pub fn run(&mut self, command: &str, limit: Duration) -> Outcome<Vec<String>> {
        let marker = format!("mf{:x}", random_word());
        writeln!(
            self.input,
            "{command}; printf '%s%s %s\\n' {} {} \"$?\"",
            &marker[..2],
            &marker[2..]
        )?;
        self.input.flush()?;
        let deadline = Instant::now() + limit;
        let mut output = Vec::new();
        while let Some(line) = self.next_line(deadline) {
            if let Some((before, status)) = line.split_once(&marker) {
                if !before.trim().is_empty() {
                    output.push(before.trim().to_owned());
                }
                output.push(format!("status {}", status.trim()));
                return Ok(output);
            }
            output.push(line);
        }
        Err(format!("the {} did not finish {command:?}", self.role).into())
    }
}

impl Console {
    pub fn install(&mut self, path: &str, contents: &str) -> Outcome<()> {
        let limit = Duration::from_secs(10);
        self.run(&format!(": >{path}"), limit)?;
        for line in contents.lines() {
            let quoted = line.replace('\'', "'\\''");
            self.run(&format!("printf '%s\\n' '{quoted}' >>{path}"), limit)?;
        }
        let expected = contents.lines().map(|line| line.len() + 1).sum::<usize>();
        let output = self.run(&format!("wc -c <{path}"), limit)?;
        let written = output.first().and_then(|size| size.trim().parse().ok());
        if written != Some(expected) {
            return Err(format!("{path} arrived with {written:?} bytes, not {expected}").into());
        }
        Ok(())
    }
}

pub fn random_word() -> u64 {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).map_or(0, |()| u64::from_le_bytes(bytes))
}

#[derive(Debug, Default)]
pub struct Tally {
    failed: bool,
}

impl Tally {
    pub fn check(&mut self, label: &str, good: bool, detail: &str) {
        self.failed |= !good;
        println!("{}  {label}: {detail}", if good { "PASS" } else { "FAIL" });
    }

    pub fn passed(&self) -> bool {
        !self.failed
    }
}
