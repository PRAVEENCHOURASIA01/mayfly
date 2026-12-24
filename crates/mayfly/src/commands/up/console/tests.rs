use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::style::Color;

use super::app::{App, Layer, Page, Question, Wish};
use super::theme::{Depth, Theme, ThemeName};
use super::{embers, view};
use crate::session::size::Profile;
use crate::session::state::{
    Finding, Isolation, Level, MachineFacts, ProbeReport, RelayFacts, ReleaseFacts, Reply, Stage,
    State, TorFacts, Traffic,
};
use crate::vm::qemu::locking::MemoryLock;

fn theme(depth: Depth) -> Theme {
    Theme {
        name: ThemeName::Dusk,
        depth,
    }
}

fn app(state: State) -> App {
    App::new(state, theme(Depth::Full))
}

fn fresh() -> State {
    State::new("HVF".to_owned(), Profile::Lite, None)
}

fn report() -> ProbeReport {
    let finding = |index: usize| Finding {
        name: format!("probe number {index}"),
        reply: if index < 4 {
            Reply::Answered
        } else {
            Reply::Silent
        },
        control: index < 4,
    };
    ProbeReport {
        findings: (0..26).map(finding).collect(),
        connections_to_this_computer: 0,
        took_ms: 3200,
    }
}

fn ready() -> State {
    let machine = |total, used, after| MachineFacts {
        running: true,
        reporting: true,
        ready: true,
        ready_after_ms: Some(after),
        memory_mib: total,
        memory_used_mib: Some(used),
    };
    let relay = |country: &str, name: &str| RelayFacts {
        name: name.to_owned(),
        country: country.to_owned(),
    };
    State {
        stage: Stage::Ready,
        uptime_ms: 862_000,
        release: Some(ReleaseFacts {
            version: "0.1.0".to_owned(),
            serial: 2_026_122_401,
            tor_browser: "16.0.4".to_owned(),
            checked_in_ms: 214,
        }),
        gateway: machine(512, 187, 9100),
        desktop: machine(2048, 733, 3200),
        tor: TorFacts {
            percent: 100,
            summary: "Done".to_owned(),
        },
        circuit: vec![
            relay("DE", "firstrelay"),
            relay("NL", "secondrelay"),
            relay("US", "thirdrelay"),
        ],
        traffic: Traffic {
            received: 2_211_298,
            sent: 140_000,
            received_per_second: 48_200,
            sent_per_second: 3_100,
            reports: 1,
        },
        isolation: Isolation::Passed(report()),
        memory_lock: MemoryLock::NotLocked {
            reason: "QEMU cannot lock memory on macOS, which encrypts its swap".to_owned(),
        },
        ..fresh()
    }
}

fn shown_ready() -> App {
    let mut app = app(fresh());
    app.hear(ready());
    app
}

fn screen(app: &App, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| view::draw(frame, app)).unwrap();
    text(&terminal)
}

fn text(terminal: &Terminal<TestBackend>) -> String {
    let buffer = terminal.backend().buffer();
    buffer
        .content
        .chunks(usize::from(buffer.area.width))
        .map(|row| {
            row.iter()
                .map(ratatui::buffer::Cell::symbol)
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn press(app: &mut App, code: KeyCode) -> Option<Wish> {
    app.press(KeyEvent::new(code, KeyModifiers::NONE))
}

fn enter(app: &mut App, text: &str) -> Option<Wish> {
    press(app, KeyCode::Char(':'));
    for letter in text.chars() {
        press(app, KeyCode::Char(letter));
    }
    press(app, KeyCode::Enter)
}

fn contains(screen: &str, wanted: &[&str]) {
    for text in wanted {
        assert!(screen.contains(text), "{text:?} is missing from\n{screen}");
    }
}

#[test]
fn the_dashboard_shows_every_fact_at_80_by_24() {
    let screen = screen(&shown_ready(), 80, 24);
    contains(
        &screen,
        &[
            "mayfly  READY",
            "dusk  lite  HVF  age 00:14:22",
            "DE firstrelay",
            "NL secondrelay",
            "US thirdrelay",
            "entry",
            "middle",
            "exit",
            "SEALED",
            "22 paths shut",
            "VERIFIED",
            "in 214 ms",
            "NOT LOCKED",
            "187/512 MiB",
            "733/2048 MiB",
            "100%",
            "in 48.2 KB/s",
            "out 3.1 KB/s",
            "Isolation: passed, 26 probes in 3200 ms.",
            "new identity",
            "q quit",
        ],
    );
}

#[test]
fn nothing_is_claimed_before_it_is_known() {
    let mut app = app(fresh());
    app.hear(fresh());
    let screen = screen(&app, 80, 24);
    contains(&screen, &["CHECKING", "being checked", "not checked", "0%"]);
    for early in ["SEALED", "VERIFIED", "READY", "LOCKED"] {
        assert!(!screen.contains(early), "{early} in\n{screen}");
    }
}

#[test]
fn a_leak_and_an_unproved_check_never_look_sealed() {
    let mut leak = ready();
    leak.isolation = Isolation::Failed(report());
    let mut unproved = ready();
    unproved.isolation = Isolation::Inconclusive {
        reason: "4 control probes got no answer".to_owned(),
        report: report(),
    };
    for (state, wanted) in [(leak, "OPEN"), (unproved, "NOT PROVED")] {
        let mut app = shown_ready();
        app.hear(state);
        let screen = screen(&app, 80, 24);
        contains(&screen, &[wanted]);
        assert!(!screen.contains("SEALED"));
    }
}

#[test]
fn the_wing_is_lit_by_the_real_percentage() {
    let lit = |percent: u8| {
        let mut state = fresh();
        state.tor.percent = percent;
        state.stage = Stage::Starting;
        let mut app = app(fresh());
        app.hear(state);
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal.draw(|frame| view::draw(frame, &app)).unwrap();
        let cells = &terminal.backend().buffer().content;
        let of = |color: Color| {
            cells
                .iter()
                .filter(|cell| {
                    cell.fg == color
                        && cell
                            .symbol()
                            .starts_with(|letter| ('\u{2800}'..='\u{28ff}').contains(&letter))
                })
                .count()
        };
        (
            of(Color::Rgb(0xFF, 0xB4, 0x54)),
            of(Color::Rgb(0x4A, 0x3F, 0x5E)),
        )
    };
    let (none, all) = lit(0);
    assert_eq!(none, 0);
    assert_eq!(lit(45), (all * 45 / 100, all - all * 45 / 100));
    assert_eq!(lit(100), (all, 0));
}

#[test]
fn serious_messages_are_shown_in_full() {
    let mut app = shown_ready();
    let mut state = ready();
    let text = "The desktop machine broke the channel rules (a frame is too long). Treat it as compromised and burn the session.";
    state.notice(Level::Error, text);
    app.hear(state);
    let joined = screen(&app, 80, 24)
        .lines()
        .map(|line| line.trim_matches(['│', ' ']))
        .collect::<Vec<_>>()
        .join(" ");
    contains(&joined, &["ERROR: The desktop machine broke", text]);
}

#[test]
fn a_long_relay_name_stays_in_its_panel() {
    let mut state = ready();
    state.circuit[1].name = "x".repeat(300);
    let mut app = shown_ready();
    app.hear(state);
    contains(&screen(&app, 80, 24), &["…", "middle", "VERIFIED"]);
}

#[test]
fn a_small_window_says_so_and_still_asks() {
    let mut app = shown_ready();
    let joined = screen(&app, 60, 20)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    contains(&joined, &["READY", "60 by 20", "80 by 24"]);
    press(&mut app, KeyCode::Char('q'));
    contains(&screen(&app, 60, 20), &["Burn it?", "y or n"]);
    for (width, height) in [(1, 1), (3, 2), (80, 1), (1, 24)] {
        screen(&app, width, height);
    }
}

#[test]
fn every_page_fits_every_allowed_size() {
    for (width, height) in [(80, 24), (81, 25), (132, 43), (250, 90)] {
        for page in [
            Page::Circuit,
            Page::Checks,
            Page::Throughput,
            Page::Log,
            Page::Help,
        ] {
            let mut app = shown_ready();
            screen(&app, width, height);
            app.layer = Layer::Page(page);
            screen(&app, width, height);
            press(&mut app, KeyCode::Char('G'));
            screen(&app, width, height);
        }
    }
}

#[test]
fn the_checks_page_lists_every_probe() {
    let mut app = shown_ready();
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.layer, Layer::Page(Page::Checks));
    let screen = screen(&app, 100, 80);
    for index in 0..26 {
        contains(&screen, &[&format!("probe number {index} ")]);
    }
    contains(&screen, &["QEMU cannot lock memory on macOS"]);
}

#[test]
fn help_states_the_limits() {
    let mut app = shown_ready();
    press(&mut app, KeyCode::Char('?'));
    contains(
        &screen(&app, 100, 40),
        &[
            "does not make you untraceable",
            "Not independently audited",
            "Not endorsed or sponsored by",
        ],
    );
}

#[test]
fn quitting_asks_and_burning_does_not() {
    let mut app = shown_ready();
    assert_eq!(press(&mut app, KeyCode::Char('q')), None);
    assert_eq!(app.layer, Layer::Ask(Question::Quit));
    assert_eq!(press(&mut app, KeyCode::Enter), None);
    assert_eq!(press(&mut app, KeyCode::Esc), None);
    assert_eq!(app.layer, Layer::Dashboard);
    press(&mut app, KeyCode::Char('q'));
    assert_eq!(press(&mut app, KeyCode::Char('y')), Some(Wish::Burn));
    assert_eq!(enter(&mut app, "burn"), Some(Wish::Burn));
    assert_eq!(enter(&mut app, "q!"), Some(Wish::Burn));
}

#[test]
fn two_interrupts_burn_and_one_asks() {
    let mut app = shown_ready();
    let interrupt = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    assert_eq!(app.press(interrupt), None);
    assert_eq!(app.layer, Layer::Ask(Question::Quit));
    assert_eq!(app.press(interrupt), Some(Wish::Burn));
}

#[test]
fn actions_wait_until_the_desktop_is_ready() {
    let mut early = app(fresh());
    assert_eq!(press(&mut early, KeyCode::Char('n')), None);
    assert_eq!(early.layer, Layer::Dashboard);
    assert_eq!(press(&mut early, KeyCode::Char('L')), None);
    let mut app = shown_ready();
    assert_eq!(press(&mut app, KeyCode::Char('L')), Some(Wish::Probe));
    press(&mut app, KeyCode::Char('n'));
    assert_eq!(press(&mut app, KeyCode::Char('y')), Some(Wish::NewIdentity));
}

#[test]
fn themes_change_and_are_kept() {
    let mut app = shown_ready();
    assert_eq!(
        press(&mut app, KeyCode::Char('t')),
        Some(Wish::KeepTheme(ThemeName::Nymph))
    );
    assert_eq!(
        enter(&mut app, "theme dawn"),
        Some(Wish::KeepTheme(ThemeName::Dawn))
    );
    contains(&screen(&app, 80, 24), &["dawn  lite"]);
}

#[test]
fn without_color_every_state_is_still_a_word() {
    let mut app = App::new(fresh(), theme(Depth::Plain));
    app.hear(ready());
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    terminal.draw(|frame| view::draw(frame, &app)).unwrap();
    contains(&text(&terminal), &["SEALED", "NOT LOCKED", "READY"]);
    assert!(
        terminal
            .backend()
            .buffer()
            .content
            .iter()
            .all(|cell| cell.fg == Color::Reset && cell.bg == Color::Reset)
    );
}

#[test]
fn the_graph_gets_one_bar_for_each_report() {
    let mut app = shown_ready();
    assert_eq!(app.history.len(), 1);
    let mut same = ready();
    same.uptime_ms += 5000;
    app.hear(same.clone());
    assert_eq!(app.history.len(), 1);
    same.traffic.reports = 2;
    app.hear(same);
    assert_eq!(app.history.len(), 2);
}

#[test]
fn the_burn_shows_the_real_time_and_ends_empty() {
    for part in [0.0, 0.3, 0.6, 0.99] {
        for (width, height) in [(80, 24), (200, 60), (10, 3), (1, 1)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal
                .draw(|frame| {
                    embers::draw(
                        frame,
                        theme(Depth::Full),
                        "Burned. Both machines stopped in 7 ms.",
                        part,
                    );
                })
                .unwrap();
            if width >= 80 {
                contains(&text(&terminal), &["Both machines stopped in 7 ms."]);
            }
        }
    }
}
