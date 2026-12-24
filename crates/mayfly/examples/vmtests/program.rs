use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use mayfly_os::vm::Role;
use rustix::process::{Pid, Signal, kill_process};
use serde_json::Value;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

use crate::control::Control;
use crate::support::{Console, Outcome};

const CONSOLE_LIMIT: Duration = Duration::from_secs(20);
const COMMAND_LIMIT: Duration = Duration::from_secs(200);

#[derive(Clone, Debug)]
pub struct Program {
    binary: PathBuf,
    home: PathBuf,
    key: PathBuf,
}

#[derive(Debug)]
pub struct Finished {
    pub code: Option<i32>,
    pub out: String,
    pub err: String,
    pub took: Duration,
}

impl Finished {
    pub fn summary(&self) -> String {
        let text = if self.err.trim().is_empty() {
            &self.out
        } else {
            &self.err
        };
        format!(
            "exit {}, {}",
            self.code.map_or("none".to_owned(), |code| code.to_string()),
            text.trim().lines().last().unwrap_or("no output")
        )
    }
}

impl Program {
    pub fn new(home: &Path, key: &Path) -> Outcome<Self> {
        let binary = env::current_exe()?
            .parent()
            .and_then(Path::parent)
            .map(|folder| folder.join("mayfly"))
            .filter(|binary| binary.exists())
            .ok_or("build the mayfly program with the diagnostics feature first")?;
        Ok(Program {
            binary,
            home: home.canonicalize()?,
            key: key.canonicalize()?,
        })
    }

    pub fn home(&self) -> &Path {
        &self.home
    }

    fn command(&self, words: &[&str]) -> Command {
        let mut command = Command::new(&self.binary);
        command
            .args(words)
            .env("MAYFLY_HOME", &self.home)
            .env("MAYFLY_TEST_KEYS", &self.key)
            .env("MAYFLY_TEST_HIDDEN", "1")
            .env("MAYFLY_TEST_CONSOLES", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    pub fn run(&self, words: &[&str]) -> Outcome<Finished> {
        self.tell(words, "")
    }

    pub fn tell(&self, words: &[&str], input: &str) -> Outcome<Finished> {
        let started = Instant::now();
        let mut child = self.command(words).stdin(Stdio::piped()).spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(input.as_bytes()).ok();
        }
        let out = collect(child.stdout.take());
        let err = collect(child.stderr.take());
        let status = wait(&mut child, COMMAND_LIMIT)?;
        Ok(Finished {
            code: status.code(),
            took: started.elapsed(),
            out: out.recv()?,
            err: err.recv()?,
        })
    }

    pub fn up(&self, words: &[&str]) -> Outcome<Running> {
        let mut all = vec!["up", "--lite"];
        all.extend(words);
        let mut child = self.command(&all).spawn()?;
        let (sender, lines) = mpsc::channel();
        let out = child.stdout.take().ok_or("no output pipe")?;
        let err = child.stderr.take().ok_or("no error pipe")?;
        let errors = sender.clone();
        thread::spawn(move || {
            BufReader::new(out)
                .lines()
                .map_while(Result::ok)
                .for_each(|line| drop(sender.send(line)));
        });
        thread::spawn(move || {
            BufReader::new(err)
                .lines()
                .map_while(Result::ok)
                .for_each(|line| drop(errors.send(line)));
        });
        Ok(Running {
            child,
            lines,
            seen: Vec::new(),
            record: self.home.join("session.json"),
        })
    }
}

fn collect(source: Option<impl Read + Send + 'static>) -> Receiver<String> {
    let (sender, text) = mpsc::channel();
    thread::spawn(move || {
        let mut all = String::new();
        if let Some(mut source) = source {
            source.read_to_string(&mut all).ok();
        }
        sender.send(all).ok();
    });
    text
}

fn wait(child: &mut Child, limit: Duration) -> Outcome<ExitStatus> {
    let deadline = Instant::now() + limit;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        if Instant::now() > deadline {
            child.kill()?;
            return Err("a command did not finish in time".into());
        }
        thread::sleep(Duration::from_millis(2));
    }
}

#[derive(Debug)]
pub struct Running {
    child: Child,
    lines: Receiver<String>,
    pub seen: Vec<String>,
    record: PathBuf,
}

impl Running {
    pub fn wait_for(&mut self, wanted: &str, limit: Duration) -> Outcome<String> {
        if let Some(line) = self.seen.iter().find(|line| line.contains(wanted)) {
            return Ok(line.clone());
        }
        self.wait_for_next(wanted, limit)
    }

    pub fn wait_for_next(&mut self, wanted: &str, limit: Duration) -> Outcome<String> {
        let deadline = Instant::now() + limit;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.lines.recv_timeout(left) {
                Ok(line) => {
                    self.seen.push(line.clone());
                    if line.contains(wanted) {
                        return Ok(line);
                    }
                }
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        Err(format!(
            "mayfly up never printed {wanted:?}. It printed:\n  {}",
            self.seen.join("\n  ")
        )
        .into())
    }

    pub fn folder(&self) -> Outcome<PathBuf> {
        let record: Value = serde_json::from_slice(&fs::read(&self.record)?)?;
        record["folder"]
            .as_str()
            .map(PathBuf::from)
            .ok_or_else(|| "the session record names no folder".into())
    }

    pub fn console(&self, role: Role) -> Outcome<Console> {
        let path = self.folder()?.join(format!("{role}-console.sock"));
        let deadline = Instant::now() + CONSOLE_LIMIT;
        loop {
            match Console::open(role, &path) {
                Ok(mut console) => {
                    console.wait_until_ready(CONSOLE_LIMIT)?;
                    return Ok(console);
                }
                Err(error) if Instant::now() > deadline => return Err(error.into()),
                Err(_) => thread::sleep(Duration::from_millis(10)),
            }
        }
    }

    pub fn control(&self) -> Outcome<Control> {
        Control::open(&self.folder()?.join("control.sock"))
    }

    pub fn signal(&self, signal: Signal) -> Outcome<()> {
        let id = i32::try_from(self.child.id())?;
        kill_process(Pid::from_raw(id).ok_or("no process")?, signal)?;
        Ok(())
    }

    pub fn finish(mut self, limit: Duration) -> Outcome<Finished> {
        let started = Instant::now();
        let status = wait(&mut self.child, limit)?;
        let took = started.elapsed();
        self.seen.extend(self.lines.iter());
        Ok(Finished {
            code: status.code(),
            out: self.seen.join("\n"),
            err: String::new(),
            took,
        })
    }
}

pub fn machines(folder: &Path) -> Outcome<Vec<(u32, Role)>> {
    let folder = folder.to_str().ok_or("the folder name is not text")?;
    let mut system = System::new().map_err(|error| error.to_string())?;
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always),
    );
    Ok(system
        .processes()
        .iter()
        .filter(|(_, process)| process.thread_kind().is_none())
        .filter_map(|(id, process)| {
            let line = process
                .cmd()
                .iter()
                .map(|word| word.to_string_lossy())
                .collect::<Vec<_>>()
                .join(" ");
            let ours = line.contains("qemu-system-") && line.contains(folder);
            let role = if line.contains("desktop-channel.sock") {
                Role::Desktop
            } else {
                Role::Gateway
            };
            ours.then_some((id.as_u32(), role))
        })
        .collect())
}

pub fn gone(folder: &Path, limit: Duration) -> Outcome<Option<Duration>> {
    let started = Instant::now();
    loop {
        if machines(folder)?.is_empty() {
            return Ok(Some(started.elapsed()));
        }
        if started.elapsed() > limit {
            return Ok(None);
        }
        thread::sleep(Duration::from_millis(10));
    }
}
