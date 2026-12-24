mod app;
mod embers;
mod facts;
mod keys;
mod orders;
#[cfg(test)]
mod tests;
pub mod theme;
mod view;
mod wing;

use std::fs;
use std::io::{self, IsTerminal, Write};
use std::thread;
use std::time::Duration;

use clap::ValueEnum;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::Event;

use super::narrator::farewell;
use super::plain;
use crate::commands::signals::Signals;
use crate::home::Home;
use crate::session::Session;
use crate::session::state::Ending;
use crate::trouble::Hold;
use app::{App, Wish};
use keys::Keys;
use theme::{Depth, Theme, ThemeName};

const PAUSE: Duration = Duration::from_millis(40);

#[derive(Debug)]
pub struct Look {
    pub theme: Option<ThemeName>,
    pub animate: bool,
}

pub fn is_possible() -> bool {
    io::stdout().is_terminal() && io::stdin().is_terminal()
}

pub fn watch(session: Session, signals: &Signals, home: &Home, look: &Look) -> io::Result<Ending> {
    let opened = ratatui::try_init().and_then(|terminal| Ok((terminal, Keys::listen()?)));
    let (mut terminal, keys) = match opened {
        Ok(opened) => opened,
        Err(error) => {
            ratatui::try_restore().ok();
            eprintln!("mayfly: this terminal cannot show the dashboard: {error}");
            return plain::watch(session, signals);
        }
    };
    let theme = Theme {
        name: look.theme.or_else(|| saved(home)).unwrap_or_default(),
        depth: Depth::detect(),
    };
    let hold = Hold::start();
    let mut app = App::new(session.state(), theme);
    let shown = follow(&mut terminal, &keys, &session, signals, home, &mut app);
    if shown.is_err() {
        session.burn();
    }
    while !session.is_over() {
        thread::sleep(Duration::from_millis(1));
    }
    let state = session.state();
    app.hear(state.clone());
    let ending = session.finish();
    let last = farewell(&ending, &state).to_string();
    let quiet = matches!(ending, Ending::Burned | Ending::DesktopClosed);
    if shown.is_ok() && look.animate && quiet {
        embers::play(&mut terminal, &keys, app.theme, &last).ok();
    }
    ratatui::try_restore().ok();
    drop(hold);
    let mut out = io::stdout().lock();
    for entry in app.serious() {
        let text = entry.to_string();
        if text != last {
            writeln!(out, "{text}").ok();
        }
    }
    writeln!(out, "{last}").ok();
    Ok(ending)
}

fn follow(
    terminal: &mut DefaultTerminal,
    keys: &Keys,
    session: &Session,
    signals: &Signals,
    home: &Home,
    app: &mut App,
) -> io::Result<()> {
    let mut answered = 0;
    let mut stale = true;
    while !session.is_over() {
        stale |= app.hear(session.state());
        let mut wishes = Vec::new();
        if signals.must_stop() {
            wishes.push(Wish::Burn);
        }
        while answered < signals.interrupts() {
            answered += 1;
            stale = true;
            wishes.extend(app.interrupt());
        }
        let mut pause = if stale || !wishes.is_empty() {
            Duration::ZERO
        } else {
            PAUSE
        };
        while let Some(event) = keys.next(pause)? {
            pause = Duration::ZERO;
            stale = true;
            if let Event::Key(key) = event
                && key.is_press()
            {
                wishes.extend(app.press(key));
            }
        }
        for wish in wishes {
            match wish {
                Wish::Burn => {
                    session.burn();
                    return Ok(());
                }
                Wish::NewIdentity => session.new_identity(),
                Wish::Probe => session.probe(),
                Wish::Redraw => terminal.clear()?,
                Wish::KeepTheme(name) => {
                    if let Err(error) = fs::write(home.theme(), name.label()) {
                        app.warn(format!("The theme could not be saved: {error}."));
                    }
                }
            }
        }
        if stale {
            terminal.draw(|frame| view::draw(frame, app))?;
            stale = false;
        }
    }
    Ok(())
}

fn saved(home: &Home) -> Option<ThemeName> {
    let text = fs::read_to_string(home.theme()).ok()?;
    ThemeName::from_str(text.trim(), true).ok()
}
