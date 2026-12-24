use std::collections::VecDeque;
use std::time::Instant;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::orders::{self, Order};
use super::theme::{Theme, ThemeName};
use crate::commands::up::narrator::{Entry, Narrator, Tone};
use crate::commands::up::plain::SECOND_CHANCE;
use crate::session::state::{Stage, State};

const MOST_ENTRIES: usize = 500;
const MOST_SAMPLES: usize = 600;
const LONGEST_COMMAND: usize = 60;
const DAY_MS: u64 = 24 * 60 * 60 * 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Circuit,
    Checks,
    Throughput,
    Log,
    Help,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Question {
    Quit,
    NewIdentity,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Layer {
    Dashboard,
    Page(Page),
    Ask(Question),
    Command(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    Burn,
    NewIdentity,
    Probe,
    KeepTheme(ThemeName),
    Redraw,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sample {
    pub received: u64,
    pub sent: u64,
}

#[derive(Debug)]
pub struct App {
    pub state: State,
    pub theme: Theme,
    pub focus: Page,
    pub layer: Layer,
    pub log: VecDeque<Entry>,
    pub back: usize,
    pub down: usize,
    pub history: VecDeque<Sample>,
    pub was_ready: bool,
    narrator: Narrator,
    warned: Option<Instant>,
    aged: bool,
}

impl App {
    pub fn new(state: State, theme: Theme) -> Self {
        App {
            narrator: Narrator::new(state.clone()),
            state,
            theme,
            focus: Page::Checks,
            layer: Layer::Dashboard,
            log: VecDeque::new(),
            back: 0,
            down: 0,
            history: VecDeque::new(),
            was_ready: false,
            warned: None,
            aged: false,
        }
    }

    pub fn hear(&mut self, state: State) -> bool {
        let same_second = state.uptime_ms / 1000 == self.state.uptime_ms / 1000;
        let unchanged = same_second && {
            self.state.uptime_ms = state.uptime_ms;
            self.state == state
        };
        if unchanged {
            return false;
        }
        for entry in self.narrator.compare(&state) {
            self.write(entry);
        }
        if state.traffic.reports > self.state.traffic.reports {
            if self.history.len() == MOST_SAMPLES {
                self.history.pop_front();
            }
            self.history.push_back(Sample {
                received: state.traffic.received_per_second,
                sent: state.traffic.sent_per_second,
            });
        }
        self.state = state;
        if self.state.stage == Stage::Ready && !self.was_ready {
            self.was_ready = true;
            self.say("The lamp is lit. Make it count.");
        }
        if self.state.uptime_ms >= DAY_MS && !self.aged {
            self.aged = true;
            self.say("A day old. Most adult mayflies do not get this far.");
        }
        true
    }

    pub fn serious(&self) -> impl Iterator<Item = &Entry> {
        self.log
            .iter()
            .filter(|entry| matches!(entry.tone, Tone::Warning | Tone::Error))
    }

    pub fn warn(&mut self, text: String) {
        self.write(Entry {
            at_ms: self.state.uptime_ms,
            tone: Tone::Warning,
            text,
        });
    }

    pub fn interrupt(&mut self) -> Option<Wish> {
        let again = self
            .warned
            .is_some_and(|warned| warned.elapsed() < SECOND_CHANCE);
        if again || self.layer == Layer::Ask(Question::Quit) {
            return Some(Wish::Burn);
        }
        self.warned = Some(Instant::now());
        self.layer = Layer::Ask(Question::Quit);
        None
    }

    pub fn press(&mut self, key: KeyEvent) -> Option<Wish> {
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            return match key.code {
                KeyCode::Char('c') => self.interrupt(),
                KeyCode::Char('l') => Some(Wish::Redraw),
                _ => None,
            };
        }
        match self.layer.clone() {
            Layer::Dashboard => self.press_on_dashboard(key.code),
            Layer::Page(page) => self.press_on_page(page, key.code),
            Layer::Ask(question) => self.answer(question, key.code),
            Layer::Command(text) => self.edit(text, key.code),
        }
    }

    fn press_on_dashboard(&mut self, key: KeyCode) -> Option<Wish> {
        match key {
            KeyCode::Char('j') | KeyCode::Down => match self.focus {
                Page::Log => self.back = self.back.saturating_sub(1),
                _ => self.focus = self.below(),
            },
            KeyCode::Char('k') | KeyCode::Up => match self.focus {
                Page::Log => self.back += 1,
                _ => self.focus = self.above(),
            },
            KeyCode::Char('g') | KeyCode::Home if self.focus == Page::Log => {
                self.back = usize::MAX;
            }
            KeyCode::Char('G') | KeyCode::End if self.focus == Page::Log => self.back = 0,
            KeyCode::Char('l') | KeyCode::Right | KeyCode::Tab => self.focus = self.after(),
            KeyCode::Char('h') | KeyCode::Left | KeyCode::BackTab => self.focus = self.before(),
            KeyCode::Enter => self.open(self.focus),
            other => return self.press_anywhere(other),
        }
        None
    }

    fn press_on_page(&mut self, page: Page, key: KeyCode) -> Option<Wish> {
        match key {
            KeyCode::Esc | KeyCode::Enter | KeyCode::Backspace => self.layer = Layer::Dashboard,
            KeyCode::Char('q') => self.layer = Layer::Dashboard,
            KeyCode::Char('?') if page == Page::Help => self.layer = Layer::Dashboard,
            KeyCode::Char('j') | KeyCode::Down => self.down = self.down.saturating_add(1),
            KeyCode::Char('k') | KeyCode::Up => self.down = self.down.saturating_sub(1),
            KeyCode::Char('g') | KeyCode::Home => self.down = 0,
            KeyCode::Char('G') | KeyCode::End => self.down = usize::MAX,
            other => return self.press_anywhere(other),
        }
        None
    }

    fn press_anywhere(&mut self, key: KeyCode) -> Option<Wish> {
        match key {
            KeyCode::Char('q') => self.layer = Layer::Ask(Question::Quit),
            KeyCode::Char('n') => return self.obey(Order::Ask(Question::NewIdentity)),
            KeyCode::Char('L') => return self.obey(Order::Wish(Wish::Probe)),
            KeyCode::Char('t') => return self.obey(Order::Theme(None)),
            KeyCode::Char(':') => self.layer = Layer::Command(String::new()),
            KeyCode::Char('?') => self.open(Page::Help),
            _ => {}
        }
        None
    }

    fn answer(&mut self, question: Question, key: KeyCode) -> Option<Wish> {
        match key {
            KeyCode::Char('y' | 'Y') => {
                self.layer = Layer::Dashboard;
                Some(match question {
                    Question::Quit => Wish::Burn,
                    Question::NewIdentity => Wish::NewIdentity,
                })
            }
            KeyCode::Char('n' | 'N' | 'q') | KeyCode::Esc => {
                self.layer = Layer::Dashboard;
                self.warned = None;
                None
            }
            _ => None,
        }
    }

    fn edit(&mut self, mut text: String, key: KeyCode) -> Option<Wish> {
        match key {
            KeyCode::Esc => self.layer = Layer::Dashboard,
            KeyCode::Enter => {
                self.layer = Layer::Dashboard;
                if !text.trim().is_empty() {
                    return self.obey(orders::parse(&text));
                }
            }
            KeyCode::Backspace => {
                self.layer = match text.pop() {
                    Some(_) => Layer::Command(text),
                    None => Layer::Dashboard,
                };
            }
            KeyCode::Tab | KeyCode::Right => {
                if let Some(whole) = orders::complete(&text) {
                    self.layer = Layer::Command(whole.to_owned());
                }
            }
            KeyCode::Char(letter) if text.len() < LONGEST_COMMAND => {
                text.push(letter);
                self.layer = Layer::Command(text);
            }
            _ => {}
        }
        None
    }

    fn obey(&mut self, order: Order) -> Option<Wish> {
        let needs_a_desktop = matches!(
            order,
            Order::Wish(Wish::Probe) | Order::Ask(Question::NewIdentity)
        );
        if needs_a_desktop && self.state.stage != Stage::Ready {
            self.say("The desktop is not ready for that yet.");
            return None;
        }
        match order {
            Order::Wish(wish) => return Some(wish),
            Order::Ask(question) => self.layer = Layer::Ask(question),
            Order::Show(page) => self.open(page),
            Order::Theme(name) => {
                self.theme.name = name.unwrap_or_else(|| self.theme.name.next());
                return Some(Wish::KeepTheme(self.theme.name));
            }
            Order::Age => {
                let age = self.state.uptime_ms / 60_000;
                self.say(&format!(
                    "Some adult mayflies live for less than five minutes. This session has had {age}."
                ));
            }
            Order::Say(text) => self.say(text),
            Order::Unknown => {
                self.say("Never heard of it. Press ? for the ones that exist.");
            }
        }
        None
    }

    fn open(&mut self, page: Page) {
        self.down = if page == Page::Log { usize::MAX } else { 0 };
        self.layer = Layer::Page(page);
    }

    fn say(&mut self, text: &str) {
        self.write(Entry {
            at_ms: self.state.uptime_ms,
            tone: Tone::Note,
            text: text.to_owned(),
        });
    }

    fn write(&mut self, entry: Entry) {
        if self.log.len() == MOST_ENTRIES {
            self.log.pop_front();
        }
        self.log.push_back(entry);
    }

    fn after(&self) -> Page {
        match self.focus {
            Page::Circuit => Page::Checks,
            Page::Checks => Page::Throughput,
            Page::Throughput => Page::Log,
            Page::Log | Page::Help => Page::Circuit,
        }
    }

    fn before(&self) -> Page {
        match self.focus {
            Page::Circuit => Page::Log,
            Page::Checks | Page::Help => Page::Circuit,
            Page::Throughput => Page::Checks,
            Page::Log => Page::Throughput,
        }
    }

    fn below(&self) -> Page {
        match self.focus {
            Page::Checks => Page::Throughput,
            _ => Page::Log,
        }
    }

    fn above(&self) -> Page {
        match self.focus {
            Page::Throughput => Page::Checks,
            other => other,
        }
    }
}
