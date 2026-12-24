use std::collections::BTreeMap;
use std::fmt;
use std::net::SocketAddr;

use serde::Deserialize;
use thiserror::Error;

const LONGEST_LINE: usize = 2048;
const MOST_LINES: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Transport {
    Vanilla,
    Obfs4,
    MeekLite,
    Webtunnel,
    Snowflake,
    Conjure,
}

impl Transport {
    fn from_word(word: &str) -> Option<Self> {
        match word {
            "obfs4" => Some(Transport::Obfs4),
            "meek_lite" => Some(Transport::MeekLite),
            "webtunnel" => Some(Transport::Webtunnel),
            "snowflake" => Some(Transport::Snowflake),
            "conjure" => Some(Transport::Conjure),
            _ => None,
        }
    }

    pub fn plugin(self) -> Option<&'static str> {
        match self {
            Transport::Vanilla => None,
            Transport::Obfs4 | Transport::MeekLite | Transport::Webtunnel => Some(
                "meek_lite,obfs4,webtunnel exec /usr/lib/mayfly/tor/pluggable_transports/lyrebird",
            ),
            Transport::Snowflake => {
                Some("snowflake exec /usr/lib/mayfly/tor/pluggable_transports/lyrebird")
            }
            Transport::Conjure => Some(
                "conjure exec /usr/lib/mayfly/tor/pluggable_transports/conjure-client -registerURL https://registration.refraction.network/api",
            ),
        }
    }

    pub fn needs_names(self) -> bool {
        !matches!(self, Transport::Vanilla | Transport::Obfs4)
    }

    pub fn needs_datagrams(self) -> bool {
        matches!(self, Transport::Snowflake | Transport::Conjure)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bridge {
    pub transport: Transport,
    line: String,
}

impl fmt::Display for Bridge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.line)
    }
}

#[derive(Debug, PartialEq, Eq, Error)]
pub enum BridgeError {
    #[error("bridge line {0} is longer than {LONGEST_LINE} characters")]
    TooLong(usize),
    #[error("more than {MOST_LINES} bridge lines were given")]
    TooMany,
    #[error("bridge line {0} contains a character that is not allowed")]
    Character(usize),
    #[error("bridge line {0} does not start with a known transport or an address")]
    Transport(usize),
    #[error("bridge line {0} has no usable address and port")]
    Address(usize),
    #[error("bridge line {0} has a fingerprint that is not 40 hexadecimal digits")]
    Fingerprint(usize),
    #[error("no bridge lines were given")]
    Empty,
    #[error("this release has no built-in {0} bridges")]
    NoBuiltIn(String),
    #[error("the built-in bridge list is damaged")]
    BuiltInList,
}

#[derive(Deserialize)]
struct BuiltIn {
    bridges: BTreeMap<String, Vec<String>>,
}

pub fn built_in(list: &str, name: &str) -> Result<Vec<Bridge>, BridgeError> {
    let mut list: BuiltIn = serde_json::from_str(list).map_err(|_| BridgeError::BuiltInList)?;
    let lines = list
        .bridges
        .remove(name)
        .ok_or_else(|| BridgeError::NoBuiltIn(name.to_owned()))?;
    parse(&lines.join("\n"))
}

pub fn parse(text: &str) -> Result<Vec<Bridge>, BridgeError> {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    if lines.is_empty() {
        return Err(BridgeError::Empty);
    }
    if lines.len() > MOST_LINES {
        return Err(BridgeError::TooMany);
    }
    lines
        .iter()
        .enumerate()
        .map(|(index, line)| parse_line(index + 1, line))
        .collect()
}

fn parse_line(number: usize, line: &str) -> Result<Bridge, BridgeError> {
    if line.len() > LONGEST_LINE {
        return Err(BridgeError::TooLong(number));
    }
    if !line.chars().all(allowed) {
        return Err(BridgeError::Character(number));
    }
    let mut words = line.split(' ').filter(|word| !word.is_empty()).peekable();
    let first = *words.peek().ok_or(BridgeError::Transport(number))?;
    let transport = if first.parse::<SocketAddr>().is_ok() {
        Transport::Vanilla
    } else {
        words.next();
        Transport::from_word(first).ok_or(BridgeError::Transport(number))?
    };
    let address = words
        .next()
        .and_then(|word| word.parse::<SocketAddr>().ok())
        .filter(|address| address.port() != 0)
        .filter(|address| address.is_ipv4() || transport.needs_names())
        .ok_or(BridgeError::Address(number))?;
    let mut rest: Vec<&str> = words.collect();
    let fingerprint = rest
        .first()
        .copied()
        .filter(|word| !word.contains('='))
        .map(str::to_owned);
    if let Some(fingerprint) = &fingerprint {
        if fingerprint.len() != 40 || !fingerprint.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(BridgeError::Fingerprint(number));
        }
        rest.remove(0);
    }
    if rest.iter().any(|word| !word.contains('=')) {
        return Err(BridgeError::Fingerprint(number));
    }
    let mut parts = Vec::new();
    if transport != Transport::Vanilla {
        parts.push(first.to_owned());
    }
    parts.push(address.to_string());
    parts.extend(fingerprint);
    parts.extend(rest.into_iter().map(str::to_owned));
    Ok(Bridge {
        transport,
        line: parts.join(" "),
    })
}

fn allowed(character: char) -> bool {
    character.is_ascii_alphanumeric() || " .:,/+=_-?&%@[]".contains(character)
}

#[cfg(test)]
mod tests {
    use super::*;

    const OBFS4: &str = "obfs4 37.218.245.14:38224 D9A82D2F9C2F65A18407B1D2B764F130847F8B5D cert=bjRaMrr1BRiAW8IE9U5z27fQaYgOhX1UCmOpg2pFpoMvo6ZgQMzLsaTzzQNTlm7hNcb+Sg iat-mode=0";

    #[test]
    fn a_published_obfs4_line_survives_unchanged() {
        let bridges = parse(OBFS4).unwrap();
        assert_eq!(bridges[0].transport, Transport::Obfs4);
        assert_eq!(bridges[0].to_string(), OBFS4);
        assert!(!bridges[0].transport.needs_names());
    }

    #[test]
    fn a_plain_bridge_needs_no_transport() {
        let bridges = parse("198.51.100.7:443 D9A82D2F9C2F65A18407B1D2B764F130847F8B5D").unwrap();
        assert_eq!(bridges[0].transport, Transport::Vanilla);
        assert_eq!(bridges[0].transport.plugin(), None);
    }

    #[test]
    fn a_line_cannot_add_settings_to_the_configuration() {
        assert_eq!(
            parse("obfs4 1.2.3.4:5 cert=a\u{b}SocksPort"),
            Err(BridgeError::Character(1))
        );
        assert_eq!(
            parse("obfs4 1.2.3.4:5 cert=a #x"),
            Err(BridgeError::Character(1))
        );
        assert_eq!(
            parse("obfs4 1.2.3.4:5 cert=a\nSocksPort 0.0.0.0:1"),
            Err(BridgeError::Transport(2))
        );
        assert_eq!(
            parse("obfs4 1.2.3.4:5 \"cert\"=a"),
            Err(BridgeError::Character(1))
        );
    }

    #[test]
    fn wrong_addresses_and_fingerprints_are_named_by_line() {
        assert_eq!(parse("obfs4 example.com:443"), Err(BridgeError::Address(1)));
        assert_eq!(parse("obfs4 1.2.3.4:0"), Err(BridgeError::Address(1)));
        assert_eq!(
            parse("obfs4 [2001:db8::1]:443"),
            Err(BridgeError::Address(1))
        );
        assert_eq!(
            parse(&format!("{OBFS4}\nobfs4 1.2.3.4:5 ABC")),
            Err(BridgeError::Fingerprint(2))
        );
    }

    #[test]
    fn a_placeholder_ipv6_address_is_accepted_where_the_transport_ignores_it() {
        let line = "webtunnel [2001:db8::1]:443 D9A82D2F9C2F65A18407B1D2B764F130847F8B5D url=https://example.com/path";
        assert_eq!(parse(line).unwrap()[0].to_string(), line);
    }

    #[test]
    fn size_limits_hold() {
        assert_eq!(parse(" \n \n"), Err(BridgeError::Empty));
        assert_eq!(
            parse(&vec!["1.2.3.4:5"; MOST_LINES + 1].join("\n")),
            Err(BridgeError::TooMany)
        );
        assert_eq!(
            parse(&format!(
                "obfs4 1.2.3.4:5 cert={}",
                "a".repeat(LONGEST_LINE)
            )),
            Err(BridgeError::TooLong(1))
        );
    }

    #[test]
    fn built_in_names_come_from_the_signed_bundle() {
        let list =
            format!("{{\"recommendedDefault\":\"obfs4\",\"bridges\":{{\"obfs4\":[\"{OBFS4}\"]}}}}");
        assert_eq!(built_in(&list, "obfs4").unwrap().len(), 1);
        assert_eq!(
            built_in(&list, "meek"),
            Err(BridgeError::NoBuiltIn("meek".to_owned()))
        );
        assert_eq!(built_in("[]", "obfs4"), Err(BridgeError::BuiltInList));
    }
}
