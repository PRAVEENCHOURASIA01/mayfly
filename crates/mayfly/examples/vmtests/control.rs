use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

use crate::support::Outcome;

#[derive(Debug)]
pub struct Control {
    stream: BufReader<UnixStream>,
}

impl Control {
    pub fn open(path: &Path) -> Outcome<Self> {
        let stream = UnixStream::connect(path)?;
        stream.set_read_timeout(Some(Duration::from_secs(10)))?;
        let mut control = Control {
            stream: BufReader::new(stream),
        };
        control.read()?;
        control.execute("qmp_capabilities", &json!({}))?;
        Ok(control)
    }

    pub fn screenshot(&mut self, path: &Path) -> Outcome<()> {
        self.execute("screendump", &json!({ "filename": path, "format": "png" }))
    }

    pub fn press(&mut self, keys: &[&str]) -> Outcome<()> {
        let keys: Vec<Value> = keys
            .iter()
            .map(|key| json!({ "type": "qcode", "data": key }))
            .collect();
        self.execute("send-key", &json!({ "keys": keys, "hold-time": 20 }))?;
        thread::sleep(Duration::from_millis(45));
        Ok(())
    }

    pub fn enter(&mut self, text: &str) -> Outcome<()> {
        for letter in text.chars() {
            let name = match letter {
                ' ' => "spc".to_owned(),
                '-' => "minus".to_owned(),
                'a'..='z' | '0'..='9' => letter.to_string(),
                other => return Err(format!("{other:?} cannot be typed here").into()),
            };
            self.press(&[&name])?;
        }
        self.press(&["ret"])
    }

    fn execute(&mut self, command: &str, arguments: &Value) -> Outcome<()> {
        let request = json!({ "execute": command, "arguments": arguments });
        writeln!(self.stream.get_mut(), "{request}")?;
        loop {
            let reply = self.read()?;
            if let Some(error) = reply.get("error") {
                return Err(format!("{command} failed: {error}").into());
            }
            if reply.get("return").is_some() {
                return Ok(());
            }
        }
    }

    fn read(&mut self) -> Outcome<Value> {
        let mut line = String::new();
        self.stream.read_line(&mut line)?;
        Ok(serde_json::from_str(&line)?)
    }
}
