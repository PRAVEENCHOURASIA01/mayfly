#![allow(clippy::unwrap_used)]

use std::io::Cursor;
use std::net::Ipv4Addr;

use mayfly_channel::*;

fn text<const LIMIT: usize>(text: &str) -> Text<LIMIT> {
    Text::new(text).unwrap()
}

fn from_guest() -> Vec<FromGuest> {
    let relay = Relay {
        name: text("relay"),
        country: text("NL"),
    };
    vec![
        FromGuest::Hello(Role::Gateway),
        FromGuest::Hello(Role::Desktop),
        FromGuest::Tor {
            percent: 100,
            summary: text("Done"),
        },
        FromGuest::Circuit(Circuit {
            relays: vec![relay; MOST_RELAYS],
        }),
        FromGuest::Circuit(Circuit::default()),
        FromGuest::Traffic {
            received: u64::MAX,
            sent: 0,
        },
        FromGuest::Health(Health {
            ready: true,
            uptime_seconds: 3,
            memory_total: 4,
            memory_available: 5,
        }),
        FromGuest::CircuitsRenewed,
        FromGuest::Probe(Probe {
            name: text("internet-tcp"),
            reply: Reply::NotSent,
            control: true,
        }),
        FromGuest::ProbesDone { count: 30 },
        FromGuest::ExportStart { size: 9 },
        FromGuest::ExportData(vec![7; LONGEST_PAYLOAD]),
        FromGuest::ExportEnd,
        FromGuest::ExportRefused(ExportRefusal::Missing),
        FromGuest::ExportRefused(ExportRefusal::NotAFile),
        FromGuest::ExportRefused(ExportRefusal::Unreadable),
        FromGuest::ExportRefused(ExportRefusal::Changed),
        FromGuest::ExportRefused(ExportRefusal::Busy),
    ]
}

fn frame(message: &impl Message) -> Vec<u8> {
    let mut bytes = Vec::new();
    write_frame(&mut bytes, message).unwrap();
    bytes
}

fn read<M: Message>(bytes: &[u8]) -> Result<M, ChannelError> {
    FrameReader::new(Cursor::new(bytes)).read()
}

#[test]
fn every_message_survives_the_trip() {
    for message in from_guest() {
        assert_eq!(read::<FromGuest>(&frame(&message)).unwrap(), message);
    }
    for message in [
        ToGuest::RenewCircuits,
        ToGuest::RunProbes {
            address: Ipv4Addr::new(192, 0, 2, 7),
            port: 4000,
        },
        ToGuest::Export(GuestPath::new("Documents/näme.txt").unwrap()),
    ] {
        assert_eq!(read::<ToGuest>(&frame(&message)).unwrap(), message);
    }
}

#[test]
fn a_cut_message_is_never_accepted() {
    for message in from_guest() {
        let whole = frame(&message);
        for length in 0..whole.len().min(200) {
            assert!(read::<FromGuest>(&whole[..length]).is_err());
        }
    }
}

#[test]
fn one_extra_byte_is_refused() {
    for message in from_guest() {
        if matches!(message, FromGuest::ExportData(_)) {
            continue;
        }
        let mut bytes = frame(&message);
        bytes.push(0);
        let length = u32::from_be_bytes([bytes[2], bytes[3], bytes[4], bytes[5]]) + 1;
        bytes[2..6].copy_from_slice(&length.to_be_bytes());
        assert!(matches!(
            read::<FromGuest>(&bytes),
            Err(ChannelError::Malformed(_))
        ));
    }
}

#[test]
fn a_huge_length_is_refused_before_any_memory_is_reserved() {
    let bytes = [VERSION, 10, 0xff, 0xff, 0xff, 0xff];
    assert!(matches!(
        read::<FromGuest>(&bytes),
        Err(ChannelError::TooLong(u32::MAX))
    ));
}

#[test]
fn unknown_versions_and_kinds_are_refused() {
    assert!(matches!(
        read::<FromGuest>(&[2, 1, 0, 0, 0, 1, 0]),
        Err(ChannelError::Version(2))
    ));
    assert!(matches!(
        read::<FromGuest>(&[VERSION, 99, 0, 0, 0, 0]),
        Err(ChannelError::Kind(99))
    ));
}

#[test]
fn terminal_control_bytes_never_reach_the_host() {
    for bad in [0x1b, 0x07, 0x00, 0x7f, 0x9b, 0xc2] {
        let bytes = [VERSION, 2, 0, 0, 0, 3, 50, 1, bad];
        assert!(read::<FromGuest>(&bytes).is_err(), "{bad:#x}");
    }
    assert_eq!(
        Text::<8>::cleaned("a\u{1b}[31mb\u{202e}c").as_str(),
        "a[31mbc"
    );
}

#[test]
fn impossible_values_are_refused() {
    let too_many = [VERSION, 3, 0, 0, 0, 1, 9];
    let too_much = [VERSION, 2, 0, 0, 0, 2, 101, 0];
    let no_flag = [VERSION, 1, 0, 0, 0, 1, 2];
    for bytes in [&too_many[..], &too_much, &no_flag] {
        assert!(matches!(
            read::<FromGuest>(bytes),
            Err(ChannelError::Malformed(_))
        ));
    }
}
