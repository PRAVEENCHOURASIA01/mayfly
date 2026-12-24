use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph, Sparkline};

use super::app::{App, Layer, Page, Question, Sample};
use super::facts;
use super::orders;
use super::theme::Ink;
use super::wing::Wing;
use crate::commands::size;
use crate::commands::up::narrator::{Entry, Tone};
use crate::session::size::Profile;
use crate::session::state::{Isolation, Reply};

const WIDTH: u16 = 80;
const HEIGHT: u16 = 24;
const TOP: u16 = 13;
const TIME: usize = 10;
const PROMISE: &str = "Mayfly does not make you untraceable. Not independently audited.";

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    frame.render_widget(Block::new().style(app.theme.ground()), area);
    if area.width < WIDTH || area.height < HEIGHT {
        return small(frame, app, area);
    }
    let [top, body, bottom] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(area);
    header(frame, app, top);
    match app.layer {
        Layer::Page(page) => open_page(frame, app, page, body),
        _ if app.was_ready => dashboard(frame, app, body),
        _ => boot(frame, app, body),
    }
    footer(frame, app, bottom);
    if let Layer::Ask(question) = app.layer {
        dialog(frame, app, question, body);
    }
}

fn small(frame: &mut Frame, app: &App, area: Rect) {
    let (stage, _) = facts::stage(app.state.stage);
    let text = match app.layer {
        Layer::Ask(question) => format!("{} y or n", ask(question)),
        _ => format!(
            "{stage}. This window is {} by {}. The dashboard needs {WIDTH} by {HEIGHT}. The session goes on. q quits.",
            area.width, area.height
        ),
    };
    let lines = wrap(&text, usize::from(area.width));
    frame.render_widget(
        Paragraph::new(lines.into_iter().map(Line::from).collect::<Vec<_>>()),
        area,
    );
}

fn header(frame: &mut Frame, app: &App, area: Rect) {
    let theme = app.theme;
    let (stage, ink) = facts::stage(app.state.stage);
    let left = Line::from(vec![
        Span::styled(
            " mayfly  ",
            theme.ink(Ink::Lamp).add_modifier(Modifier::BOLD),
        ),
        Span::styled(stage, theme.ink(ink).add_modifier(Modifier::BOLD)),
    ]);
    let profile = match app.state.profile {
        Profile::Full => "full",
        Profile::Lite => "lite",
    };
    let right = Line::from(vec![
        Span::styled(
            format!(
                "{}  {profile}  {}  age ",
                theme.name.label(),
                app.state.acceleration
            ),
            theme.ink(Ink::Muted),
        ),
        Span::styled(
            format!("{} ", facts::clock(app.state.uptime_ms)),
            theme.ink(Ink::Text),
        ),
    ]);
    frame.render_widget(Paragraph::new(left), area);
    frame.render_widget(Paragraph::new(right).alignment(Alignment::Right), area);
}

fn footer(frame: &mut Frame, app: &App, area: Rect) {
    let theme = app.theme;
    if let Layer::Command(text) = &app.layer {
        let rest = orders::complete(text).map_or("", |whole| &whole[text.len()..]);
        let line = Line::from(vec![
            Span::styled(" :", theme.ink(Ink::Lamp)),
            Span::styled(text.clone(), theme.ink(Ink::Text)),
            Span::styled(rest, theme.ink(Ink::Muted)),
        ]);
        frame.render_widget(Paragraph::new(line).style(theme.panel()), area);
        let column = area.x + 2 + u16::try_from(text.len()).unwrap_or(0);
        frame.set_cursor_position((column.min(area.right() - 1), area.y));
        return;
    }
    let keys: &[(&str, &str)] = match app.layer {
        Layer::Page(_) => &[("j k", "move"), ("esc", "back"), (":", "command")],
        Layer::Ask(_) => &[("y", "yes"), ("n", "no")],
        _ if app.was_ready => &[
            (":", "command"),
            ("n", "new identity"),
            ("L", "leak test"),
            ("t", "theme"),
            ("?", "help"),
            ("q", "quit"),
        ],
        _ => &[
            (":", "command"),
            ("t", "theme"),
            ("?", "help"),
            ("q", "quit"),
        ],
    };
    let mut spans = vec![Span::raw(" ")];
    for (key, action) in keys {
        spans.push(Span::styled(*key, theme.ink(Ink::Lamp)));
        spans.push(Span::styled(format!(" {action}   "), theme.ink(Ink::Muted)));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn boot(frame: &mut Frame, app: &App, area: Rect) {
    let theme = app.theme;
    let [top, log, promise] = Layout::vertical([
        Constraint::Percentage(60),
        Constraint::Min(5),
        Constraint::Length(1),
    ])
    .areas(area);
    let [left, right] = halves(top);
    let place = Rect {
        x: left.x + 2,
        y: left.y + 1,
        width: left.width.saturating_sub(4).min(76),
        height: left.height.saturating_sub(2).min(24),
    };
    let wing = Wing::draw(place.width, place.height);
    let lit = wing.lit(app.state.tor.percent);
    for (index, cell) in wing.cells.iter().enumerate() {
        let ink = if index < lit { Ink::Lamp } else { Ink::Line };
        if let Some(target) = frame
            .buffer_mut()
            .cell_mut((place.x + cell.column, place.y + cell.row))
        {
            target.set_char(cell.symbol).set_style(theme.ink(ink));
        }
    }
    let middle = Rect {
        y: right.y + right.height.saturating_sub(8) / 2,
        height: 8.min(right.height),
        ..right
    };
    checks(frame, app, middle);
    entries(frame, app, log);
    frame.render_widget(
        Paragraph::new(format!(" {PROMISE}")).style(theme.ink(Ink::Muted)),
        promise,
    );
}

fn dashboard(frame: &mut Frame, app: &App, area: Rect) {
    let extra = area.height.saturating_sub(HEIGHT - 2) / 3;
    let [top, log] =
        Layout::vertical([Constraint::Length(TOP + extra), Constraint::Min(5)]).areas(area);
    let [left, right] = halves(top);
    let [above, below] = Layout::vertical([Constraint::Length(8), Constraint::Min(5)]).areas(right);
    circuit(frame, app, left);
    checks(frame, app, above);
    throughput(frame, app, below);
    entries(frame, app, log);
}

fn halves(area: Rect) -> [Rect; 2] {
    Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(area)
}

fn frame_of(app: &App, page: Page, title: String) -> Block<'static> {
    let focused = app.was_ready && app.layer == Layer::Dashboard && app.focus == page;
    let ink = if focused { Ink::Lamp } else { Ink::Line };
    let title_style = if focused {
        app.theme.ink(Ink::Lamp).add_modifier(Modifier::BOLD)
    } else {
        app.theme.ink(Ink::Muted)
    };
    Block::bordered()
        .border_style(app.theme.ink(ink))
        .title(Span::styled(format!(" {title} "), title_style))
}

fn circuit(frame: &mut Frame, app: &App, area: Rect) {
    let theme = app.theme;
    let title = app
        .state
        .bridge
        .as_ref()
        .map_or("circuit".to_owned(), |bridge| {
            format!("circuit through {bridge}")
        });
    let block = frame_of(app, Page::Circuit, title);
    let inside = block.inner(area);
    let relays = &app.state.circuit;
    let link = || Line::styled("   │", theme.ink(Ink::Line));
    let end = |text: &'static str| Line::styled(format!(" {text}"), theme.ink(Ink::Muted));
    let mut lines = vec![end("this computer")];
    if relays.is_empty() {
        lines.push(link());
        lines.push(Line::styled("   no open circuit", theme.ink(Ink::Muted)));
    }
    let spacious = relays.len() * 2 + 3 <= usize::from(inside.height);
    let room = usize::from(inside.width).saturating_sub(17);
    for (index, relay) in relays.iter().enumerate() {
        if spacious {
            lines.push(link());
        }
        lines.push(Line::from(vec![
            Span::styled("   ● ", theme.ink(Ink::Lamp)),
            Span::styled(format!("{:<3}", relay.country), theme.ink(Ink::Text)),
            Span::styled(
                format!("{:<room$} ", shorten(&relay.name, room)),
                theme.ink(Ink::Text),
            ),
            Span::styled(
                facts::role(index, relays.len(), app.state.bridge.is_some()),
                theme.ink(Ink::Muted),
            ),
        ]));
    }
    if !relays.is_empty() {
        if spacious {
            lines.push(link());
        }
        lines.push(end("the internet"));
    }
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn checks(frame: &mut Frame, app: &App, area: Rect) {
    let theme = app.theme;
    let block = frame_of(app, Page::Checks, "checks".to_owned());
    let room = usize::from(block.inner(area).width).saturating_sub(24);
    let lines: Vec<_> = facts::all(&app.state)
        .into_iter()
        .map(|fact| {
            Line::from(vec![
                Span::styled(format!(" {:<11}", fact.name), theme.ink(Ink::Muted)),
                Span::styled(
                    format!("{:<12}", fact.state),
                    theme.ink(fact.ink).add_modifier(Modifier::BOLD),
                ),
                Span::styled(shorten(&fact.short, room), theme.ink(Ink::Text)),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn rates(app: &App) -> Line<'static> {
    let theme = app.theme;
    let latest = |pick: fn(&Sample) -> u64| {
        app.history
            .back()
            .map_or(facts::UNKNOWN.to_owned(), |sample| {
                format!("{}/s", size(pick(sample)))
            })
    };
    Line::from(vec![
        Span::styled(" in ", theme.ink(Ink::Muted)),
        Span::styled(
            format!("{:<13}", latest(|sample| sample.received)),
            theme.ink(Ink::Text),
        ),
        Span::styled("out ", theme.ink(Ink::Muted)),
        Span::styled(latest(|sample| sample.sent), theme.ink(Ink::Text)),
    ])
}

fn throughput(frame: &mut Frame, app: &App, area: Rect) {
    let block = frame_of(app, Page::Throughput, "throughput".to_owned());
    let inside = block.inner(area);
    frame.render_widget(block, area);
    let [text, bars] = Layout::vertical([Constraint::Length(1), Constraint::Min(1)]).areas(inside);
    frame.render_widget(Paragraph::new(rates(app)), text);
    graph(frame, app, bars, |sample| sample.received);
}

fn graph(frame: &mut Frame, app: &App, area: Rect, pick: fn(&Sample) -> u64) {
    let skipped = app.history.len().saturating_sub(usize::from(area.width));
    let bars: Vec<u64> = app.history.iter().skip(skipped).map(pick).collect();
    let used = u16::try_from(bars.len())
        .unwrap_or(area.width)
        .min(area.width);
    let place = Rect {
        x: area.right() - used,
        width: used,
        ..area
    };
    frame.render_widget(
        Sparkline::default()
            .data(bars)
            .style(app.theme.ink(Ink::Wing)),
        place,
    );
}

fn entries(frame: &mut Frame, app: &App, area: Rect) {
    let block = frame_of(app, Page::Log, "log".to_owned());
    let inside = block.inner(area);
    let lines = log_lines(app, inside.width);
    let height = usize::from(inside.height);
    let most = lines.len().saturating_sub(height);
    let first = most - app.back.min(most);
    let shown: Vec<_> = lines.into_iter().skip(first).take(height).collect();
    frame.render_widget(Paragraph::new(shown).block(block), area);
}

fn log_lines(app: &App, width: u16) -> Vec<Line<'static>> {
    let theme = app.theme;
    let room = usize::from(width).saturating_sub(TIME + 1);
    app.log
        .iter()
        .flat_map(|entry| {
            let style = theme.ink(ink_of(entry));
            let time = facts::clock(entry.at_ms);
            let text = match entry.tone {
                Tone::Note => entry.text.clone(),
                _ => entry.to_string(),
            };
            wrap(&text, room)
                .into_iter()
                .enumerate()
                .map(move |(index, part)| {
                    let label = if index == 0 { time.as_str() } else { "" };
                    Line::from(vec![
                        Span::styled(format!(" {label:<TIME$}"), theme.ink(Ink::Muted)),
                        Span::styled(part, style),
                    ])
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

fn ink_of(entry: &Entry) -> Ink {
    match entry.tone {
        Tone::Plain => Ink::Text,
        Tone::Note => Ink::Muted,
        Tone::Warning => Ink::Warn,
        Tone::Error => Ink::Alarm,
    }
}

fn open_page(frame: &mut Frame, app: &App, page: Page, area: Rect) {
    let title = match page {
        Page::Circuit => "circuit",
        Page::Checks => "checks",
        Page::Throughput => "throughput",
        Page::Log => "log",
        Page::Help => "help",
    };
    let block = Block::bordered()
        .border_style(app.theme.ink(Ink::Lamp))
        .title(Span::styled(
            format!(" {title} "),
            app.theme.ink(Ink::Lamp).add_modifier(Modifier::BOLD),
        ));
    let inside = block.inner(area);
    frame.render_widget(block, area);
    if page == Page::Throughput {
        return throughput_page(frame, app, inside);
    }
    let width = usize::from(inside.width).saturating_sub(2);
    let lines = match page {
        Page::Circuit => circuit_page(app, width),
        Page::Checks => checks_page(app, width),
        Page::Log => log_lines(app, inside.width),
        Page::Help | Page::Throughput => help_page(app, width),
    };
    let most = lines.len().saturating_sub(usize::from(inside.height));
    let shown: Vec<_> = lines
        .into_iter()
        .skip(app.down.min(most))
        .take(usize::from(inside.height))
        .collect();
    frame.render_widget(Paragraph::new(shown), inside);
}

fn paragraph(app: &App, ink: Ink, text: &str, width: usize) -> Vec<Line<'static>> {
    wrap(text, width)
        .into_iter()
        .map(|part| Line::styled(format!(" {part}"), app.theme.ink(ink)))
        .collect()
}

fn circuit_page(app: &App, width: usize) -> Vec<Line<'static>> {
    let state = &app.state;
    let mut lines = Vec::new();
    for (index, relay) in state.circuit.iter().enumerate() {
        lines.push(Line::from(vec![
            Span::styled(
                format!(
                    " {:<8}",
                    facts::role(index, state.circuit.len(), state.bridge.is_some())
                ),
                app.theme.ink(Ink::Muted),
            ),
            Span::styled(format!("{:<4}", relay.country), app.theme.ink(Ink::Lamp)),
            Span::styled(
                shorten(&relay.name, width.saturating_sub(13)),
                app.theme.ink(Ink::Text),
            ),
        ]));
    }
    if state.circuit.is_empty() {
        lines.extend(paragraph(app, Ink::Text, "No circuit is open.", width));
    }
    lines.push(Line::default());
    for text in [
        "This is the circuit of the newest connection. Tor Browser uses a separate one for each site, so several can be open at once.",
        "The Tor software looks up each country in its own address database. A country says where an address is registered, not who runs the relay. Relay operators choose the names themselves.",
        "Press n for new circuits and a new desktop.",
    ] {
        lines.extend(paragraph(app, Ink::Muted, text, width));
        lines.push(Line::default());
    }
    lines
}

fn checks_page(app: &App, width: usize) -> Vec<Line<'static>> {
    let theme = app.theme;
    let mut lines = Vec::new();
    for fact in facts::all(&app.state) {
        lines.push(Line::from(vec![
            Span::styled(format!(" {:<11}", fact.name), theme.ink(Ink::Muted)),
            Span::styled(fact.state, theme.ink(fact.ink).add_modifier(Modifier::BOLD)),
        ]));
        lines.extend(paragraph(app, Ink::Text, &fact.long, width));
        lines.push(Line::default());
    }
    let (Isolation::Passed(report)
    | Isolation::Failed(report)
    | Isolation::Inconclusive { report, .. }) = &app.state.isolation
    else {
        return lines;
    };
    lines.extend(paragraph(
        app,
        Ink::Muted,
        "Every probe of the last check. They run inside the desktop, so a desktop that has been taken over could lie about them. This computer counts connections to itself on its own.",
        width,
    ));
    for finding in &report.findings {
        let (text, ink) = match (finding.control, finding.reply) {
            (true, Reply::Answered) => ("answers, as it must", Ink::Wing),
            (true, Reply::Silent) => ("gives no answer, but must", Ink::Alarm),
            (false, Reply::Silent) => ("closed", Ink::Wing),
            (false, Reply::Answered) => ("OPEN", Ink::Alarm),
            (_, Reply::NotSent) => ("could not be sent", Ink::Warn),
        };
        let room = width.saturating_sub(28);
        lines.push(Line::from(vec![
            Span::styled(
                format!(" {:<room$} ", shorten(&finding.name, room)),
                theme.ink(Ink::Text),
            ),
            Span::styled(text, theme.ink(ink)),
        ]));
    }
    lines
}

fn throughput_page(frame: &mut Frame, app: &App, area: Rect) {
    let [first, first_bars, second, second_bars] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Fill(1),
        Constraint::Length(2),
        Constraint::Fill(1),
    ])
    .areas(area);
    let peak = |pick: fn(&Sample) -> u64| app.history.iter().map(pick).max().unwrap_or(0);
    let label = |name: &str, total: u64, peak: u64| {
        Paragraph::new(vec![
            Line::default(),
            Line::from(vec![
                Span::styled(format!(" {name} "), app.theme.ink(Ink::Muted)),
                Span::styled(
                    format!(
                        "{} in all, {}/s at most in {} reports",
                        size(total),
                        size(peak),
                        app.history.len()
                    ),
                    app.theme.ink(Ink::Text),
                ),
            ]),
        ])
    };
    let traffic = app.state.traffic;
    let received = peak(|sample| sample.received);
    let sent = peak(|sample| sample.sent);
    frame.render_widget(label("received", traffic.received, received), first);
    graph(frame, app, first_bars, |sample| sample.received);
    frame.render_widget(label("sent", traffic.sent, sent), second);
    graph(frame, app, second_bars, |sample| sample.sent);
}

fn help_page(app: &App, width: usize) -> Vec<Line<'static>> {
    let keys = [
        ("h l  tab", "move between panels"),
        ("j k  g G", "move inside a panel"),
        ("enter  esc", "open a panel, close it"),
        ("n", "new identity: a new desktop and new circuits"),
        ("L", "look for paths around the Tor network"),
        ("t", "next theme"),
        ("ctrl+l", "draw everything again"),
        ("q  ctrl+c", "quit. A second ctrl+c burns at once"),
        (":burn  :q!", "kill the session without asking"),
    ];
    let mut lines: Vec<_> = keys
        .into_iter()
        .map(|(key, action)| {
            Line::from(vec![
                Span::styled(format!(" {key:<13}"), app.theme.ink(Ink::Lamp)),
                Span::styled(action, app.theme.ink(Ink::Text)),
            ])
        })
        .collect();
    lines.push(Line::default());
    let commands = format!("Commands: {}.", orders::KNOWN.join(", "));
    for text in [
        commands.as_str(),
        "To copy a file out, run `mayfly export <file>` in another terminal.",
        "Mayfly does not make you untraceable. It cannot protect you on a computer that is already compromised, and websites you sign in to know who you are. If your safety depends on this, use Tails.",
        "Not independently audited. Not endorsed or sponsored by, or affiliated with, the Tor Project.",
    ] {
        lines.extend(paragraph(app, Ink::Muted, text, width));
    }
    lines
}

fn ask(question: Question) -> &'static str {
    match question {
        Question::Quit => "Everything in the desktop will be gone. That is the idea. Burn it?",
        Question::NewIdentity => {
            "The desktop will be rebuilt with new circuits. Unsaved work in it will be lost. Go on?"
        }
    }
}

fn dialog(frame: &mut Frame, app: &App, question: Question, area: Rect) {
    let theme = app.theme;
    let width = 56;
    let mut lines = vec![Line::default()];
    lines.extend(paragraph(
        app,
        Ink::Text,
        ask(question),
        usize::from(width) - 4,
    ));
    lines.push(Line::default());
    lines.push(Line::from(vec![
        Span::styled(" y ", theme.ink(Ink::Lamp).add_modifier(Modifier::BOLD)),
        Span::styled("yes    ", theme.ink(Ink::Text)),
        Span::styled("n ", theme.ink(Ink::Lamp).add_modifier(Modifier::BOLD)),
        Span::styled("no", theme.ink(Ink::Text)),
    ]));
    let height = u16::try_from(lines.len() + 2).unwrap_or(8);
    let place = Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + area.height.saturating_sub(height) / 2,
        width,
        height: height.min(area.height),
    };
    let title = match question {
        Question::Quit => " quit ",
        Question::NewIdentity => " new identity ",
    };
    frame.render_widget(Clear, place);
    frame.render_widget(
        Paragraph::new(lines).style(theme.panel()).block(
            Block::bordered()
                .border_style(theme.ink(Ink::Lamp))
                .title(Span::styled(title, theme.ink(Ink::Lamp))),
        ),
        place,
    );
}

fn shorten(text: &str, room: usize) -> String {
    if text.chars().count() <= room {
        return text.to_owned();
    }
    let kept: String = text.chars().take(room.saturating_sub(1)).collect();
    format!("{kept}…")
}

fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut lines = vec![String::new()];
    for word in text.split(' ') {
        let mut word = word;
        loop {
            let used = lines.last().map_or(0, |line| line.chars().count());
            let gap = usize::from(used > 0);
            let length = word.chars().count();
            if used + gap + length <= width {
                if let Some(line) = lines.last_mut() {
                    if gap == 1 {
                        line.push(' ');
                    }
                    line.push_str(word);
                }
                break;
            }
            if used == 0 {
                let split = word
                    .char_indices()
                    .nth(width)
                    .map_or(word.len(), |(place, _)| place);
                let (head, tail) = word.split_at(split);
                if let Some(line) = lines.last_mut() {
                    line.push_str(head);
                }
                word = tail;
            }
            lines.push(String::new());
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_is_wrapped_and_nothing_is_lost() {
        assert_eq!(wrap("one two three", 7), ["one two", "three"]);
        assert_eq!(wrap("abcdefghij", 4), ["abcd", "efgh", "ij"]);
        assert_eq!(wrap("a abcdefgh", 4), ["a", "abcd", "efgh"]);
        assert_eq!(wrap("", 4), [""]);
    }

    #[test]
    fn long_names_are_cut_with_a_mark() {
        assert_eq!(shorten("relay", 5), "relay");
        assert_eq!(shorten("relayname", 5), "rela…");
    }
}
