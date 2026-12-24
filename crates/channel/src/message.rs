use std::net::Ipv4Addr;

use crate::wire::{Reader, Writer};
use crate::{ChannelError, LONGEST_PAYLOAD, Message, Text};

pub const MOST_RELAYS: usize = 8;
const LONGEST_PATH: usize = 4096;
const FULL: u8 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Gateway,
    Desktop,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Relay {
    pub name: Text<19>,
    pub country: Text<2>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Circuit {
    pub relays: Vec<Relay>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Health {
    pub ready: bool,
    pub uptime_seconds: u64,
    pub memory_total: u64,
    pub memory_available: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reply {
    Silent,
    Answered,
    NotSent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Probe {
    pub name: Text<40>,
    pub reply: Reply,
    pub control: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportRefusal {
    Missing,
    NotAFile,
    Unreadable,
    Changed,
    Busy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FromGuest {
    Hello(Role),
    Tor { percent: u8, summary: Text<96> },
    Circuit(Circuit),
    Traffic { received: u64, sent: u64 },
    Health(Health),
    CircuitsRenewed,
    Probe(Probe),
    ProbesDone { count: u16 },
    ExportStart { size: u64 },
    ExportData(Vec<u8>),
    ExportEnd,
    ExportRefused(ExportRefusal),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuestPath(String);

impl GuestPath {
    pub fn new(path: &str) -> Result<Self, ChannelError> {
        if path.is_empty() || path.len() > LONGEST_PATH || path.contains('\0') {
            return Err(ChannelError::Malformed(
                "a path is empty, too long or invalid",
            ));
        }
        Ok(GuestPath(path.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToGuest {
    RenewCircuits,
    RunProbes { address: Ipv4Addr, port: u16 },
    Export(GuestPath),
}

impl Message for FromGuest {
    fn encode(&self) -> (u8, Vec<u8>) {
        let mut out = Writer::default();
        let kind = match self {
            FromGuest::Hello(role) => {
                out.byte(matches!(role, Role::Desktop).into());
                1
            }
            FromGuest::Tor { percent, summary } => {
                out.byte(*percent).text(summary);
                2
            }
            FromGuest::Circuit(circuit) => {
                let relays = &circuit.relays[..circuit.relays.len().min(MOST_RELAYS)];
                out.byte(relays.len() as u8);
                for relay in relays {
                    out.text(&relay.name).text(&relay.country);
                }
                3
            }
            FromGuest::Traffic { received, sent } => {
                out.long(*received).long(*sent);
                4
            }
            FromGuest::Health(health) => {
                out.byte(health.ready.into())
                    .long(health.uptime_seconds)
                    .long(health.memory_total)
                    .long(health.memory_available);
                5
            }
            FromGuest::CircuitsRenewed => 6,
            FromGuest::Probe(probe) => {
                out.text(&probe.name)
                    .byte(match probe.reply {
                        Reply::Silent => 0,
                        Reply::Answered => 1,
                        Reply::NotSent => 2,
                    })
                    .byte(probe.control.into());
                7
            }
            FromGuest::ProbesDone { count } => {
                out.short(*count);
                8
            }
            FromGuest::ExportStart { size } => {
                out.long(*size);
                9
            }
            FromGuest::ExportData(bytes) => {
                out.raw(bytes);
                10
            }
            FromGuest::ExportEnd => 11,
            FromGuest::ExportRefused(reason) => {
                out.byte(match reason {
                    ExportRefusal::Missing => 0,
                    ExportRefusal::NotAFile => 1,
                    ExportRefusal::Unreadable => 2,
                    ExportRefusal::Changed => 3,
                    ExportRefusal::Busy => 4,
                });
                12
            }
        };
        (kind, out.finish())
    }

    fn decode(kind: u8, payload: &[u8]) -> Result<Self, ChannelError> {
        let mut input = Reader::new(payload);
        let message = match kind {
            1 => FromGuest::Hello(if input.flag()? {
                Role::Desktop
            } else {
                Role::Gateway
            }),
            2 => {
                let percent = input.byte()?;
                if percent > FULL {
                    return Err(ChannelError::Malformed("a percentage is over 100"));
                }
                FromGuest::Tor {
                    percent,
                    summary: input.text()?,
                }
            }
            3 => {
                let count = usize::from(input.byte()?);
                if count > MOST_RELAYS {
                    return Err(ChannelError::Malformed("a circuit has too many relays"));
                }
                let relays = (0..count)
                    .map(|_| {
                        Ok(Relay {
                            name: input.text()?,
                            country: input.text()?,
                        })
                    })
                    .collect::<Result<_, ChannelError>>()?;
                FromGuest::Circuit(Circuit { relays })
            }
            4 => FromGuest::Traffic {
                received: input.long()?,
                sent: input.long()?,
            },
            5 => FromGuest::Health(Health {
                ready: input.flag()?,
                uptime_seconds: input.long()?,
                memory_total: input.long()?,
                memory_available: input.long()?,
            }),
            6 => FromGuest::CircuitsRenewed,
            7 => FromGuest::Probe(Probe {
                name: input.text()?,
                reply: match input.byte()? {
                    0 => Reply::Silent,
                    1 => Reply::Answered,
                    2 => Reply::NotSent,
                    _ => return Err(ChannelError::Malformed("a probe has an unknown result")),
                },
                control: input.flag()?,
            }),
            8 => FromGuest::ProbesDone {
                count: input.short()?,
            },
            9 => FromGuest::ExportStart {
                size: input.long()?,
            },
            10 => {
                let bytes = input.rest();
                if bytes.is_empty() || bytes.len() > LONGEST_PAYLOAD {
                    return Err(ChannelError::Malformed("an export block has a wrong size"));
                }
                FromGuest::ExportData(bytes.to_vec())
            }
            11 => FromGuest::ExportEnd,
            12 => FromGuest::ExportRefused(match input.byte()? {
                0 => ExportRefusal::Missing,
                1 => ExportRefusal::NotAFile,
                2 => ExportRefusal::Unreadable,
                3 => ExportRefusal::Changed,
                4 => ExportRefusal::Busy,
                _ => return Err(ChannelError::Malformed("a refusal has an unknown reason")),
            }),
            other => return Err(ChannelError::Kind(other)),
        };
        input.end()?;
        Ok(message)
    }
}

impl Message for ToGuest {
    fn encode(&self) -> (u8, Vec<u8>) {
        let mut out = Writer::default();
        let kind = match self {
            ToGuest::RenewCircuits => 1,
            ToGuest::RunProbes { address, port } => {
                out.raw(&address.octets()).short(*port);
                2
            }
            ToGuest::Export(path) => {
                out.raw(path.as_str().as_bytes());
                3
            }
        };
        (kind, out.finish())
    }

    fn decode(kind: u8, payload: &[u8]) -> Result<Self, ChannelError> {
        let mut input = Reader::new(payload);
        let message = match kind {
            1 => ToGuest::RenewCircuits,
            2 => ToGuest::RunProbes {
                address: Ipv4Addr::from(input.array::<4>()?),
                port: input.short()?,
            },
            3 => {
                let path = std::str::from_utf8(input.rest())
                    .map_err(|_| ChannelError::Malformed("a path is not UTF-8"))?;
                ToGuest::Export(GuestPath::new(path)?)
            }
            other => return Err(ChannelError::Kind(other)),
        };
        input.end()?;
        Ok(message)
    }
}
