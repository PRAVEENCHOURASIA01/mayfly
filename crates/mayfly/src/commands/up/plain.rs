use std::io::{self, Write};
use std::thread;
use std::time::{Duration, Instant};

use crate::commands::signals::Signals;
use crate::commands::status;
use crate::session::Session;
use crate::session::state::{Ending, Isolation, Level, Stage, State};

const PAUSE: Duration = Duration::from_millis(30);
const SECOND_CHANCE: Duration = Duration::from_secs(5);

pub fn watch(session: Session, signals: &Signals) -> io::Result<Ending> {
    let mut narrator = Narrator::new(session.state());
    let mut answered = 0;
    let mut warned: Option<Instant> = None;
    let mut burning = false;
    let mut out = io::stdout();
    while !session.is_over() {
        tell(&mut out, &mut narrator, session.state())?;
        if signals.must_stop() && !burning {
            burning = true;
            session.burn();
        }
        let interrupts = signals.interrupts();
        if interrupts > answered {
            let confirmed = interrupts - answered > 1
                || warned.is_some_and(|warned| warned.elapsed() < SECOND_CHANCE);
            answered = interrupts;
            if confirmed && !burning {
                burning = true;
                session.burn();
            } else if !burning {
                warned = Some(Instant::now());
                writeln!(
                    out,
                    "Unsaved work will be lost. Press Ctrl+C again within 5 seconds to burn the session."
                )?;
            }
        }
        thread::sleep(PAUSE);
    }
    tell(&mut out, &mut narrator, session.state())?;
    Ok(session.finish())
}

fn tell(out: &mut impl Write, narrator: &mut Narrator, state: State) -> io::Result<()> {
    for line in narrator.compare(state) {
        writeln!(out, "{line}")?;
    }
    out.flush()
}

struct Narrator {
    before: State,
    told: u64,
}

impl Narrator {
    fn new(state: State) -> Self {
        Narrator {
            before: state,
            told: 0,
        }
    }

    fn compare(&mut self, state: State) -> Vec<String> {
        let before = &self.before;
        let mut lines = Vec::new();
        for notice in &state.notices {
            if notice.number > self.told {
                self.told = notice.number;
                let label = match notice.level {
                    Level::Info => "Note",
                    Level::Warning => "WARNING",
                    Level::Error => "ERROR",
                };
                lines.push(format!("{label}: {}", notice.text));
            }
        }
        if let (None, Some(release)) = (&before.release, &state.release) {
            lines.push(format!(
                "Release {} ({}): signature and hashes checked in {} ms.",
                release.version, release.serial, release.checked_in_ms
            ));
        }
        if state.gateway.running && !before.gateway.running {
            lines.push(format!("Gateway: started with {}.", state.acceleration));
        }
        if state.desktop.running && !before.desktop.running {
            lines.push(format!(
                "Desktop: started with {} MiB.",
                state.desktop.memory_mib
            ));
        }
        if state.memory_lock != before.memory_lock {
            lines.push(format!("Memory: {}.", status::memory(&state.memory_lock)));
        }
        if state.tor != before.tor && state.stage != Stage::Ended {
            lines.push(format!("Tor: {}% {}", state.tor.percent, state.tor.summary));
        }
        if state.desktop.ready && !before.desktop.ready {
            lines.push(format!(
                "Desktop: ready {:.1} s after the start.",
                state.desktop.ready_after_ms.unwrap_or(state.uptime_ms) as f64 / 1000.0
            ));
        }
        if state.isolation != before.isolation
            && !matches!(state.isolation, Isolation::NotRun | Isolation::Running)
        {
            lines.push(format!(
                "Isolation: {}.",
                status::isolation(&state.isolation)
            ));
        }
        if state.stage == Stage::Ready && before.stage != Stage::Ready {
            lines.push("Ready. Everything in this desktop is lost when it closes.".to_owned());
        }
        if state.stage == Stage::Renewing && before.stage != Stage::Renewing {
            lines.push("Rebuilding the desktop with new circuits.".to_owned());
        }
        if let (None, Some(ending)) = (&before.ending, &state.ending) {
            lines.push(farewell(ending, state.stopped_in_ms));
        }
        self.before = state;
        lines
    }
}

fn farewell(ending: &Ending, stopped_in_ms: Option<u64>) -> String {
    let took = stopped_in_ms.map_or(String::new(), |took| {
        format!(" Both machines stopped in {took} ms.")
    });
    match ending {
        Ending::Burned => format!("Burned.{took}"),
        Ending::DesktopClosed => format!("The desktop was closed, so the session is gone.{took}"),
        Ending::ComputerSlept => format!(
            "This computer went to sleep, so the session was burned. Use --keep-on-sleep to change that.{took}"
        ),
        Ending::LeakFound => format!(
            "ERROR: The isolation check found a path around the Tor network. The session was stopped.{took}"
        ),
        Ending::NotVerified(reason) => format!("ERROR: {reason}. Nothing was started."),
        Ending::Failed(reason) => format!("ERROR: {reason}.{took}"),
    }
}
