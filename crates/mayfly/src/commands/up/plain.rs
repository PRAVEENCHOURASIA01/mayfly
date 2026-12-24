use std::io::{self, Write};
use std::thread;
use std::time::{Duration, Instant};

use super::narrator::Narrator;
use crate::commands::signals::Signals;
use crate::session::Session;
use crate::session::state::{Ending, State};

const PAUSE: Duration = Duration::from_millis(30);
pub const SECOND_CHANCE: Duration = Duration::from_secs(5);

pub fn watch(session: Session, signals: &Signals) -> io::Result<Ending> {
    let mut narrator = Narrator::new(session.state());
    let mut answered = 0;
    let mut warned: Option<Instant> = None;
    let mut burning = false;
    let mut out = io::stdout();
    while !session.is_over() {
        tell(&mut out, &mut narrator, &session.state())?;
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
    tell(&mut out, &mut narrator, &session.state())?;
    Ok(session.finish())
}

fn tell(out: &mut impl Write, narrator: &mut Narrator, state: &State) -> io::Result<()> {
    for entry in narrator.compare(state) {
        writeln!(out, "{entry}")?;
    }
    out.flush()
}
