use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::net::Ipv4Addr;
use std::path::Path;

const FILE_HEADER: usize = 24;
const RECORD_HEADER: usize = 16;
const ETHERNET_HEADER: usize = 14;
const IPV4: [u8; 2] = [0x08, 0x00];
const ARP: [u8; 2] = [0x08, 0x06];
const LITTLE_ENDIAN_MICROSECONDS: [u8; 4] = [0xd4, 0xc3, 0xb2, 0xa1];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Destination {
    pub address: Ipv4Addr,
    pub protocol: u8,
    pub port: u16,
}

#[derive(Debug, Default)]
pub struct Traffic {
    pub sent: BTreeMap<Destination, usize>,
    pub unexpected_frames: BTreeMap<String, usize>,
}

impl Traffic {
    pub fn sent_packets(&self) -> usize {
        self.sent.values().sum()
    }
}

pub fn read(path: &Path, guest: Ipv4Addr) -> io::Result<Traffic> {
    let bytes = fs::read(path)?;
    if bytes.get(..4) != Some(&LITTLE_ENDIAN_MICROSECONDS) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "the capture has an unknown format",
        ));
    }
    let mut traffic = Traffic::default();
    let mut rest = bytes.get(FILE_HEADER..).unwrap_or_default();
    while let Some(header) = rest.get(..RECORD_HEADER) {
        let length = u32::from_le_bytes([header[8], header[9], header[10], header[11]]) as usize;
        let Some(frame) = rest.get(RECORD_HEADER..RECORD_HEADER + length) else {
            break;
        };
        record(&mut traffic, frame, guest);
        rest = &rest[RECORD_HEADER + length..];
    }
    Ok(traffic)
}

fn record(traffic: &mut Traffic, frame: &[u8], guest: Ipv4Addr) {
    let Some(kind) = frame.get(12..14) else {
        return;
    };
    if kind == ARP {
        return;
    }
    if kind != IPV4 {
        let name = format!("ethernet type {:02x}{:02x}", kind[0], kind[1]);
        *traffic.unexpected_frames.entry(name).or_default() += 1;
        return;
    }
    let Some(packet) = frame
        .get(ETHERNET_HEADER..)
        .filter(|packet| packet.len() >= 20)
    else {
        return;
    };
    let source = Ipv4Addr::new(packet[12], packet[13], packet[14], packet[15]);
    if source != guest {
        return;
    }
    let header = usize::from(packet[0] & 0x0f) * 4;
    let port = packet
        .get(header + 2..header + 4)
        .map_or(0, |port| u16::from_be_bytes([port[0], port[1]]));
    let destination = Destination {
        address: Ipv4Addr::new(packet[16], packet[17], packet[18], packet[19]),
        protocol: packet[9],
        port,
    };
    *traffic.sent.entry(destination).or_default() += 1;
}
