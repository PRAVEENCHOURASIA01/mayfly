use clap::ValueEnum;

use super::app::{Page, Question, Wish};
use super::theme::ThemeName;

pub const KNOWN: [&str; 13] = [
    "burn",
    "checks",
    "circuit",
    "help",
    "leaktest",
    "log",
    "newid",
    "quit",
    "theme",
    "theme dawn",
    "theme dusk",
    "theme nymph",
    "throughput",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Order {
    Wish(Wish),
    Ask(Question),
    Show(Page),
    Theme(Option<ThemeName>),
    Age,
    Say(&'static str),
    Unknown,
}

pub fn parse(text: &str) -> Order {
    let words: Vec<_> = text.split_whitespace().collect();
    match words.as_slice() {
        ["burn" | "q!" | "quit!"] => Order::Wish(Wish::Burn),
        ["quit" | "q" | "exit"] => Order::Ask(Question::Quit),
        ["newid"] => Order::Ask(Question::NewIdentity),
        ["leaktest"] => Order::Wish(Wish::Probe),
        ["checks" | "status"] => Order::Show(Page::Checks),
        ["circuit"] => Order::Show(Page::Circuit),
        ["throughput"] => Order::Show(Page::Throughput),
        ["log"] => Order::Show(Page::Log),
        ["help" | "h"] => Order::Show(Page::Help),
        ["theme"] => Order::Theme(None),
        ["theme", name] => {
            ThemeName::from_str(name, true).map_or(Order::Unknown, |name| Order::Theme(Some(name)))
        }
        ["molt" | "moult"] => Order::Theme(None),
        ["imago"] => Order::Age,
        ["w" | "wq" | "x"] => Order::Say("There is nothing to write to. That is the whole point."),
        ["sudo", ..] => Order::Say("There is no sudo here. Not even for you."),
        _ => Order::Unknown,
    }
}

pub fn complete(text: &str) -> Option<&'static str> {
    KNOWN
        .into_iter()
        .find(|name| !text.is_empty() && name.starts_with(text) && *name != text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_in_the_list_works() {
        for name in KNOWN {
            assert_ne!(parse(name), Order::Unknown, "{name}");
        }
    }

    #[test]
    fn only_the_forceful_words_skip_the_question() {
        assert_eq!(parse("q"), Order::Ask(Question::Quit));
        assert_eq!(parse("q!"), Order::Wish(Wish::Burn));
        assert_eq!(parse(" burn "), Order::Wish(Wish::Burn));
    }

    #[test]
    fn completion_offers_the_first_match() {
        assert_eq!(complete("le"), Some("leaktest"));
        assert_eq!(complete("theme"), Some("theme dawn"));
        assert_eq!(complete("theme n"), Some("theme nymph"));
        assert_eq!(complete(""), None);
        assert_eq!(complete("zebra"), None);
    }
}
