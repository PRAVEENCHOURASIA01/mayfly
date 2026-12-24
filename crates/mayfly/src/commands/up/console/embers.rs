use std::io;
use std::time::{Duration, Instant};

use ratatui::DefaultTerminal;
use ratatui::Frame;
use ratatui::crossterm::event::Event;
use ratatui::layout::{Alignment, Rect};
use ratatui::widgets::{Block, Paragraph};

use super::keys::Keys;
use super::theme::{Ink, Theme};
use super::wing::Wing;

const LENGTH: Duration = Duration::from_millis(600);
const FRAME: Duration = Duration::from_millis(40);
const LEAVING: f64 = 0.55;
const RISE: f64 = 7.0;
const DRIFT: f64 = 5.0;

pub fn play(
    terminal: &mut DefaultTerminal,
    keys: &Keys,
    theme: Theme,
    farewell: &str,
) -> io::Result<()> {
    let started = Instant::now();
    loop {
        let part = started.elapsed().as_secs_f64() / LENGTH.as_secs_f64();
        if part >= 1.0 {
            return Ok(());
        }
        terminal.draw(|frame| draw(frame, theme, farewell, part))?;
        if let Some(Event::Key(_)) = keys.next(FRAME)? {
            return Ok(());
        }
    }
}

pub fn draw(frame: &mut Frame, theme: Theme, farewell: &str, part: f64) {
    let area = frame.area();
    frame.render_widget(Block::new().style(theme.ground()), area);
    let size = (area.width.min(60), area.height.saturating_sub(4).min(18));
    let left = area.x + (area.width - size.0) / 2;
    let top = area.y + (area.height.saturating_sub(size.1 + 2)) / 2;
    let wing = Wing::draw(size.0, size.1);
    let all = wing.cells.len().max(1);
    for (index, cell) in wing.cells.iter().enumerate() {
        let leaves = (1.0 - index as f64 / all as f64) * LEAVING;
        let age = (part - leaves) / (1.0 - LEAVING);
        if age >= 1.0 {
            continue;
        }
        let age = age.max(0.0);
        let sideways = (index * 7919 % 7) as f64 / 3.0 - 1.0;
        let column = f64::from(left + cell.column) + sideways * age * DRIFT;
        let row = f64::from(top + cell.row) - age * RISE;
        if column < f64::from(area.x) || row < f64::from(area.y) {
            continue;
        }
        let (symbol, ink) = match age {
            age if age <= 0.0 => (cell.symbol, Ink::Lamp),
            age if age < 0.4 => ('⠶', Ink::Lamp),
            age if age < 0.7 => ('⠢', Ink::Muted),
            _ => ('⠂', Ink::Line),
        };
        if let Some(place) = frame
            .buffer_mut()
            .cell_mut((column.round() as u16, row.round() as u16))
        {
            place.set_char(symbol).set_style(theme.ink(ink));
        }
    }
    let line = Rect {
        y: (top + size.1 + 1).min(area.bottom().saturating_sub(1)),
        height: 1.min(area.height),
        ..area
    };
    frame.render_widget(
        Paragraph::new(farewell)
            .alignment(Alignment::Center)
            .style(theme.ink(Ink::Text)),
        line,
    );
}
