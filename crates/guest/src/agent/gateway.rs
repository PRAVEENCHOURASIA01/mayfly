use std::collections::BTreeMap;
use std::error::Error;
use std::io;
use std::path::Path;
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

use mayfly_channel::{Circuit, FromGuest, MOST_RELAYS, Relay, Role, Text, ToGuest};

use super::health;
use super::port::{Port, closed};
use crate::tor::{Control, choose_circuit, parse_bootstrap, relay_address};

const CONTROL: &str = "/run/tor/control";
const COOKIE: &str = "/run/tor/cookie";
const WHILE_STARTING: Duration = Duration::from_millis(200);
const WHILE_RUNNING: Duration = Duration::from_secs(1);
const RENEWAL_LIMIT: Duration = Duration::from_secs(15);
const DONE: u8 = 100;

pub fn run() -> Result<(), Box<dyn Error>> {
    let (port, requests) = Port::open(Role::Gateway)?;
    let mut watch = Watch::default();
    loop {
        let pause = if watch.percent == DONE {
            WHILE_RUNNING
        } else {
            WHILE_STARTING
        };
        match requests.recv_timeout(pause) {
            Ok(ToGuest::RenewCircuits) => watch.renew(&port)?,
            Ok(other) => eprintln!("mayfly-guest: the gateway does not answer {other:?}"),
            Err(RecvTimeoutError::Timeout) => watch.report(&port)?,
            Err(RecvTimeoutError::Disconnected) => return Err(closed().into()),
        }
    }
}

#[derive(Debug, Default)]
struct Watch {
    control: Option<Control>,
    percent: u8,
    summary: String,
    circuit: Circuit,
    countries: BTreeMap<String, String>,
}

impl Watch {
    fn report(&mut self, port: &Port) -> Result<(), Box<dyn Error>> {
        self.question(port)?;
        port.send(&FromGuest::Health(health::read(self.percent == DONE)?))?;
        Ok(())
    }

    fn question(&mut self, port: &Port) -> Result<(), Box<dyn Error>> {
        if self.control.is_none() {
            self.control = Control::open(Path::new(CONTROL), Path::new(COOKIE)).ok();
        }
        let Some(mut control) = self.control.take() else {
            return self.progress(port, 0, "Waiting for the Tor software");
        };
        match self.ask(&mut control, port) {
            Ok(()) => {
                self.control = Some(control);
                Ok(())
            }
            Err(error) if error.is::<io::Error>() => {
                self.circuit = Circuit::default();
                port.send(&FromGuest::Circuit(Circuit::default()))?;
                self.progress(port, 0, "The Tor software is not answering")
            }
            Err(error) => Err(error),
        }
    }

    fn ask(&mut self, control: &mut Control, port: &Port) -> Result<(), Box<dyn Error>> {
        let phase = control.value("status/bootstrap-phase")?.join(" ");
        if let Some(bootstrap) = parse_bootstrap(&phase) {
            self.progress(port, bootstrap.percent, &bootstrap.summary)?;
        }
        let received = number(control, "traffic/read")?;
        let sent = number(control, "traffic/written")?;
        port.send(&FromGuest::Traffic { received, sent })?;
        let circuits = control.value("circuit-status")?;
        let streams = control.value("stream-status")?;
        let relays = choose_circuit(&circuits, &streams)
            .map(|built| built.relays)
            .unwrap_or_default()
            .into_iter()
            .take(MOST_RELAYS)
            .map(|(fingerprint, name)| {
                Ok(Relay {
                    country: Text::cleaned(&self.country(control, &fingerprint)?),
                    name: Text::cleaned(&name),
                })
            })
            .collect::<io::Result<_>>()?;
        let circuit = Circuit { relays };
        if circuit != self.circuit {
            port.send(&FromGuest::Circuit(circuit.clone()))?;
            self.circuit = circuit;
        }
        Ok(())
    }

    fn progress(&mut self, port: &Port, percent: u8, summary: &str) -> Result<(), Box<dyn Error>> {
        if (self.percent, self.summary.as_str()) != (percent, summary) {
            port.send(&FromGuest::Tor {
                percent,
                summary: Text::cleaned(summary),
            })?;
            self.percent = percent;
            self.summary = summary.to_owned();
        }
        Ok(())
    }

    fn country(&mut self, control: &mut Control, fingerprint: &str) -> io::Result<String> {
        if let Some(country) = self.countries.get(fingerprint) {
            return Ok(country.clone());
        }
        let entry = control.value(&format!("ns/id/{fingerprint}")).ok();
        let Some(address) = entry.as_deref().and_then(relay_address) else {
            return Ok("??".to_owned());
        };
        let country = control
            .value(&format!("ip-to-country/{address}"))?
            .concat()
            .to_ascii_uppercase();
        self.countries
            .insert(fingerprint.to_owned(), country.clone());
        Ok(country)
    }

    fn renew(&mut self, port: &Port) -> Result<(), Box<dyn Error>> {
        if let Some(control) = &mut self.control {
            control.ask("SETEVENTS SIGNAL")?;
            control.ask("SIGNAL NEWNYM")?;
            control.wait_for_event("SIGNAL NEWNYM", RENEWAL_LIMIT)?;
            control.ask("SETEVENTS")?;
        }
        port.send(&FromGuest::CircuitsRenewed)?;
        Ok(())
    }
}

fn number(control: &mut Control, key: &str) -> io::Result<u64> {
    control
        .value(key)?
        .concat()
        .parse()
        .map_err(|_| io::Error::other(format!("{key} is not a number")))
}
