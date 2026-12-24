use std::env;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::Duration;

use super::UpdateError;

const POLL: Duration = Duration::from_millis(100);
const ATTEMPTS: u32 = 6;
const LONGEST_COMPLAINT: u64 = 2000;
pub const REFUSED: i32 = 22;
pub const MISSING: &str = " 404";
const FIXED: [&str; 19] = [
    "--disable",
    "--fail",
    "--silent",
    "--show-error",
    "--location",
    "--max-redirs",
    "5",
    "--connect-timeout",
    "60",
    "--speed-limit",
    "1000",
    "--speed-time",
    "60",
    "--user-agent",
    "mayfly",
    "--tlsv1.2",
    "--continue-at",
    "-",
    "--globoff",
];

#[derive(Clone, Debug)]
pub struct Curl {
    program: PathBuf,
    proxy: Option<PathBuf>,
    protocols: &'static str,
}

impl Curl {
    pub fn new(proxy: Option<&Path>, plain_http: bool) -> Result<Self, UpdateError> {
        Ok(Curl {
            program: locate().ok_or(UpdateError::NoCurl)?,
            proxy: proxy.map(Path::to_owned),
            protocols: if plain_http { "=http,https" } else { "=https" },
        })
    }

    pub fn fetch(
        &self,
        address: &str,
        output: &Path,
        limit: u64,
        progress: &mut dyn FnMut(u64),
    ) -> Result<(), UpdateError> {
        let mut attempt = 0;
        let mut circuit = 0;
        loop {
            let before = length(output);
            if before > limit {
                fs::remove_file(output).map_err(|source| UpdateError::file(output, source))?;
                return Err(UpdateError::TooLarge(address.to_owned()));
            }
            circuit += 1;
            let Err(error) = self.attempt(address, output, limit, circuit, progress) else {
                return Ok(());
            };
            let resumed = length(output) > before;
            attempt = if resumed { 1 } else { attempt + 1 };
            let hopeless = error.means_missing() || matches!(error, UpdateError::TooLarge(_));
            if hopeless || attempt >= ATTEMPTS {
                return Err(error);
            }
            thread::sleep(Duration::from_secs(1));
        }
    }

    fn attempt(
        &self,
        address: &str,
        output: &Path,
        limit: u64,
        circuit: u32,
        progress: &mut dyn FnMut(u64),
    ) -> Result<(), UpdateError> {
        let mut command = self.command(address, output, limit, circuit);
        let mut child = command.spawn().map_err(UpdateError::CurlStart)?;
        let complaint = child.stderr.take().map(|errors| {
            thread::spawn(move || {
                let mut text = String::new();
                errors
                    .take(LONGEST_COMPLAINT)
                    .read_to_string(&mut text)
                    .ok();
                text
            })
        });
        let status = loop {
            if let Some(status) = child.try_wait().map_err(UpdateError::CurlStart)? {
                break status;
            }
            let size = length(output);
            if size > limit {
                stop(&mut child)?;
                return Err(UpdateError::TooLarge(address.to_owned()));
            }
            progress(size);
            thread::sleep(POLL);
        };
        progress(length(output));
        if status.success() {
            return Ok(());
        }
        let complaint = complaint
            .and_then(|reader| reader.join().ok())
            .unwrap_or_default();
        Err(UpdateError::Curl {
            code: status.code(),
            complaint: complaint
                .lines()
                .last()
                .unwrap_or("curl gave no reason")
                .trim_start_matches("curl: ")
                .to_owned(),
        })
    }

    fn command(&self, address: &str, output: &Path, limit: u64, circuit: u32) -> Command {
        let mut command = Command::new(&self.program);
        command
            .args(FIXED)
            .args(["--proto", self.protocols, "--proto-redir", self.protocols])
            .arg("--max-filesize")
            .arg(limit.to_string())
            .arg("--output")
            .arg(output);
        if let Some(proxy) = &self.proxy {
            command
                .env_clear()
                .envs(env::var_os("SystemRoot").map(|root| ("SystemRoot", root)))
                .args(["--noproxy", ""])
                .arg("--proxy")
                .arg(proxy_address(proxy, circuit));
            if let Some(drive) = proxy.ancestors().last().filter(|_| cfg!(windows)) {
                command.current_dir(drive);
            }
        }
        command
            .arg("--url")
            .arg(address)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        command
    }
}

fn proxy_address(socket: &Path, circuit: u32) -> String {
    let path: String = without_drive(&socket.to_string_lossy())
        .bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' => {
                char::from(byte).to_string()
            }
            other => format!("%{other:02X}"),
        })
        .collect();
    format!("socks5h://update:{circuit}@localhost{path}")
}

fn without_drive(path: &str) -> String {
    match path.split_once(":\\") {
        Some((_, rest)) if cfg!(windows) => format!("/{}", rest.replace('\\', "/")),
        _ => path.to_owned(),
    }
}

fn stop(child: &mut Child) -> Result<(), UpdateError> {
    child
        .kill()
        .and_then(|()| child.wait())
        .map(drop)
        .map_err(UpdateError::CurlStart)
}

fn length(path: &Path) -> u64 {
    fs::metadata(path).map_or(0, |facts| facts.len())
}

fn locate() -> Option<PathBuf> {
    let name = if cfg!(windows) { "curl.exe" } else { "curl" };
    let system = if cfg!(windows) {
        env::var_os("SystemRoot").map(|root| PathBuf::from(root).join("System32"))
    } else {
        Some(PathBuf::from("/usr/bin"))
    };
    let path = env::var_os("PATH").unwrap_or_default();
    system
        .into_iter()
        .chain(env::split_paths(&path).filter(|folder| folder.is_absolute()))
        .map(|folder| folder.join(name))
        .find(|candidate| candidate.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(proxy: Option<&Path>) -> Vec<String> {
        let curl = Curl {
            program: PathBuf::from("curl"),
            proxy: proxy.map(Path::to_owned),
            protocols: "=https",
        };
        curl.command("https://example.org/a", Path::new("/tmp/a"), 5, 1)
            .get_args()
            .map(|word| word.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn personal_curl_settings_are_ignored() {
        assert_eq!(words(None).first().map(String::as_str), Some("--disable"));
    }

    #[test]
    fn only_https_is_allowed_even_after_a_redirect() {
        let words = words(None).join(" ");
        assert!(words.contains("--proto =https --proto-redir =https"));
    }

    #[test]
    fn unusual_folder_names_reach_curl_unchanged() {
        assert_eq!(
            proxy_address(Path::new("/tmp/a b%é/s"), 2),
            "socks5h://update:2@localhost/tmp/a%20b%25%C3%A9/s"
        );
    }

    #[test]
    fn a_proxy_resolves_names_and_cannot_be_bypassed() {
        let words = words(Some(Path::new("/run/proxy.sock")));
        assert!(words.contains(&"socks5h://update:1@localhost/run/proxy.sock".to_owned()));
        let position = words.iter().position(|word| word == "--noproxy").unwrap();
        assert_eq!(words[position + 1], "");
    }
}
