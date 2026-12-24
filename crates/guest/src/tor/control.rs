use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::{Duration, Instant};

const ANSWER_LIMIT: Duration = Duration::from_secs(5);
const LONGEST_LINE: u64 = 64 * 1024;
const MOST_LINES: usize = 20_000;

#[derive(Debug)]
pub struct Control {
    input: BufReader<UnixStream>,
    output: UnixStream,
    events: Vec<String>,
}

impl Control {
    pub fn open(socket: &Path, cookie: &Path) -> io::Result<Self> {
        let cookie: String = fs::read(cookie)?
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let output = UnixStream::connect(socket)?;
        output.set_read_timeout(Some(ANSWER_LIMIT))?;
        let mut control = Control {
            input: BufReader::new(output.try_clone()?),
            output,
            events: Vec::new(),
        };
        control.ask(&format!("AUTHENTICATE {cookie}"))?;
        Ok(control)
    }

    pub fn ask(&mut self, command: &str) -> io::Result<Vec<String>> {
        write!(self.output, "{command}\r\n")?;
        self.output.flush()?;
        loop {
            let (code, lines) = self.reply()?;
            match code.as_str() {
                "250" => return Ok(lines),
                "650" => self.events.extend(lines),
                _ => return Err(io::Error::other(lines.join(" "))),
            }
        }
    }

    pub fn value(&mut self, key: &str) -> io::Result<Vec<String>> {
        let lines = self.ask(&format!("GETINFO {key}"))?;
        let mut lines = lines.into_iter();
        let first = lines
            .next()
            .and_then(|line| line.strip_prefix(key)?.strip_prefix('=').map(str::to_owned))
            .ok_or_else(|| io::Error::other(format!("no answer for {key}")))?;
        Ok(Some(first)
            .filter(|first| !first.is_empty())
            .into_iter()
            .chain(lines.filter(|line| line != "OK"))
            .collect())
    }

    pub fn wait_for_event(&mut self, wanted: &str, limit: Duration) -> io::Result<()> {
        let deadline = Instant::now() + limit;
        loop {
            if self.events.iter().any(|event| event == wanted) {
                self.events.clear();
                return Ok(());
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(io::ErrorKind::TimedOut.into());
            }
            self.output.set_read_timeout(Some(left))?;
            let reply = self.reply();
            self.output.set_read_timeout(Some(ANSWER_LIMIT))?;
            let (_, lines) = reply?;
            self.events.extend(lines);
        }
    }

    fn reply(&mut self) -> io::Result<(String, Vec<String>)> {
        let mut lines = Vec::new();
        loop {
            let line = self.line()?;
            let (code, rest) = line
                .split_at_checked(3)
                .ok_or_else(|| io::Error::other("a short answer"))?;
            let (kind, text) = rest
                .split_at_checked(1)
                .ok_or_else(|| io::Error::other("a short answer"))?;
            lines.push(text.to_owned());
            if kind == "+" {
                self.data(&mut lines)?;
            }
            if lines.len() > MOST_LINES {
                return Err(io::Error::other("an endless answer"));
            }
            if kind == " " {
                return Ok((code.to_owned(), lines));
            }
        }
    }

    fn data(&mut self, lines: &mut Vec<String>) -> io::Result<()> {
        while lines.len() <= MOST_LINES {
            let line = self.line()?;
            if line == "." {
                return Ok(());
            }
            lines.push(line.strip_prefix('.').unwrap_or(&line).to_owned());
        }
        Err(io::Error::other("an endless answer"))
    }

    fn line(&mut self) -> io::Result<String> {
        let mut line = String::new();
        let read = (&mut self.input).take(LONGEST_LINE).read_line(&mut line)?;
        if read == 0 || !line.ends_with('\n') {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        line.truncate(line.trim_end_matches(['\r', '\n']).len());
        Ok(line)
    }
}

#[cfg(test)]
mod tests {
    use std::thread;

    use super::*;

    fn answered_by(answer: &'static str) -> Control {
        let (ours, theirs) = UnixStream::pair().unwrap();
        thread::spawn(move || {
            let mut input = BufReader::new(theirs.try_clone().unwrap());
            input.read_line(&mut String::new()).unwrap();
            (&theirs).write_all(answer.as_bytes()).unwrap();
        });
        Control {
            input: BufReader::new(ours.try_clone().unwrap()),
            output: ours,
            events: Vec::new(),
        }
    }

    #[test]
    fn a_single_value_is_read() {
        let mut control = answered_by("250-traffic/read=81937\r\n250 OK\r\n");
        assert_eq!(control.value("traffic/read").unwrap(), ["81937"]);
    }

    #[test]
    fn a_list_is_read_and_events_are_kept_apart() {
        let mut control = answered_by(
            "650 SIGNAL NEWNYM\r\n250+circuit-status=\r\n1 BUILT a\r\n..2 BUILT b\r\n.\r\n250 OK\r\n",
        );
        assert_eq!(
            control.value("circuit-status").unwrap(),
            ["1 BUILT a", ".2 BUILT b"]
        );
        control
            .wait_for_event("SIGNAL NEWNYM", Duration::from_secs(1))
            .unwrap();
    }

    #[test]
    fn an_empty_list_is_empty() {
        let mut control = answered_by("250-stream-status=\r\n250 OK\r\n");
        assert!(control.value("stream-status").unwrap().is_empty());
    }

    #[test]
    fn refusals_and_cut_answers_are_errors() {
        assert!(answered_by("515 Bad\r\n").ask("AUTHENTICATE").is_err());
        assert!(answered_by("250-half").ask("GETINFO x").is_err());
        assert!(answered_by("25\r\n").ask("GETINFO x").is_err());
    }
}
