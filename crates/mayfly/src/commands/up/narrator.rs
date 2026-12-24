use std::fmt;

use crate::commands::status;
use crate::session::state::{Ending, Isolation, Level, Stage, State};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Note,
    Warning,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub at_ms: u64,
    pub tone: Tone,
    pub text: String,
}

impl fmt::Display for Entry {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self.tone {
            Tone::Plain => "",
            Tone::Note => "Note: ",
            Tone::Warning => "WARNING: ",
            Tone::Error => "ERROR: ",
        };
        write!(out, "{label}{}", self.text)
    }
}

#[derive(Debug)]
pub struct Narrator {
    before: State,
    told: u64,
}

impl Narrator {
    pub fn new(state: State) -> Self {
        Narrator {
            before: state,
            told: 0,
        }
    }

    pub fn compare(&mut self, state: &State) -> Vec<Entry> {
        let mut entries = self.notices(state);
        let before = &self.before;
        let mut tell = |text: String| {
            entries.push(Entry {
                at_ms: state.uptime_ms,
                tone: Tone::Plain,
                text,
            });
        };
        if let (None, Some(release)) = (&before.release, &state.release) {
            tell(format!(
                "Release {} ({}): signature and hashes checked in {} ms.",
                release.version, release.serial, release.checked_in_ms
            ));
        }
        if state.gateway.running && !before.gateway.running {
            tell(format!("Gateway: started with {}.", state.acceleration));
        }
        if state.desktop.running && !before.desktop.running {
            tell(format!(
                "Desktop: started with {} MiB.",
                state.desktop.memory_mib
            ));
        }
        if state.memory_lock != before.memory_lock {
            tell(format!("Memory: {}.", status::memory(&state.memory_lock)));
        }
        if state.tor != before.tor && state.stage != Stage::Ended {
            tell(format!("Tor: {}% {}", state.tor.percent, state.tor.summary));
        }
        if state.desktop.ready && !before.desktop.ready {
            tell(format!(
                "Desktop: ready {:.1} s after the start.",
                state.desktop.ready_after_ms.unwrap_or(state.uptime_ms) as f64 / 1000.0
            ));
        }
        if state.isolation != before.isolation
            && !matches!(state.isolation, Isolation::NotRun | Isolation::Running)
        {
            tell(format!(
                "Isolation: {}.",
                status::isolation(&state.isolation)
            ));
        }
        if state.stage == Stage::Ready && before.stage != Stage::Ready {
            tell("Ready. Everything in this desktop is lost when it closes.".to_owned());
        }
        if state.stage == Stage::Renewing && before.stage != Stage::Renewing {
            tell("Rebuilding the desktop with new circuits.".to_owned());
        }
        if let (None, Some(ending)) = (&before.ending, &state.ending) {
            entries.push(farewell(ending, state));
        }
        self.before = state.clone();
        entries
    }

    fn notices(&mut self, state: &State) -> Vec<Entry> {
        let told = self.told;
        let new: Vec<_> = state
            .notices
            .iter()
            .filter(|notice| notice.number > told)
            .collect();
        self.told = new.last().map_or(told, |last| last.number);
        new.into_iter()
            .map(|notice| Entry {
                at_ms: notice.at_ms,
                tone: match notice.level {
                    Level::Info => Tone::Note,
                    Level::Warning => Tone::Warning,
                    Level::Error => Tone::Error,
                },
                text: notice.text.clone(),
            })
            .collect()
    }
}

pub fn farewell(ending: &Ending, state: &State) -> Entry {
    let took = state.stopped_in_ms.map_or(String::new(), |took| {
        format!(" Both machines stopped in {took} ms.")
    });
    let (tone, text) = match ending {
        Ending::Burned => (Tone::Plain, format!("Burned.{took}")),
        Ending::DesktopClosed => (
            Tone::Plain,
            format!("The desktop was closed, so the session is gone.{took}"),
        ),
        Ending::ComputerSlept => (
            Tone::Plain,
            format!(
                "This computer went to sleep, so the session was burned. Use --keep-on-sleep to change that.{took}"
            ),
        ),
        Ending::LeakFound => (
            Tone::Error,
            format!(
                "The isolation check found a path around the Tor network. The session was stopped.{took}"
            ),
        ),
        Ending::NotVerified(reason) => (Tone::Error, format!("{reason}. Nothing was started.")),
        Ending::Failed(reason) => (Tone::Error, format!("{reason}.{took}")),
    };
    Entry {
        at_ms: state.uptime_ms,
        tone,
        text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::size::Profile;

    fn state() -> State {
        State::new("HVF".to_owned(), Profile::Lite, None)
    }

    #[test]
    fn every_notice_is_told_once() {
        let mut state = state();
        let mut narrator = Narrator::new(state.clone());
        state.notice(Level::Warning, "first");
        state.notice(Level::Error, "second");
        let told: Vec<_> = narrator
            .compare(&state)
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(told, ["WARNING: first", "ERROR: second"]);
        assert!(narrator.compare(&state).is_empty());
    }

    #[test]
    fn a_failure_is_an_error_and_a_burn_is_not() {
        let mut state = state();
        state.stopped_in_ms = Some(7);
        assert_eq!(
            farewell(&Ending::Burned, &state).to_string(),
            "Burned. Both machines stopped in 7 ms."
        );
        assert_eq!(farewell(&Ending::LeakFound, &state).tone, Tone::Error);
    }
}
