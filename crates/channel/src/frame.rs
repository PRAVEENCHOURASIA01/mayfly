use std::io::{self, Read, Write};

use crate::{ChannelError, Message};

pub const VERSION: u8 = 1;
pub const HEADER: usize = 6;
pub const LONGEST_PAYLOAD: usize = 32 * 1024;

pub fn write_frame(output: &mut impl Write, message: &impl Message) -> Result<(), ChannelError> {
    let (kind, payload) = message.encode();
    let length = u32::try_from(payload.len()).unwrap_or(u32::MAX);
    if payload.len() > LONGEST_PAYLOAD {
        return Err(ChannelError::TooLong(length));
    }
    let mut frame = Vec::with_capacity(HEADER + payload.len());
    frame.extend([VERSION, kind]);
    frame.extend(length.to_be_bytes());
    frame.extend(payload);
    output.write_all(&frame)?;
    output.flush()?;
    Ok(())
}

#[derive(Debug)]
pub struct FrameReader<R> {
    input: R,
}

impl<R: Read> FrameReader<R> {
    pub fn new(input: R) -> Self {
        FrameReader { input }
    }

    pub fn read<M: Message>(&mut self) -> Result<M, ChannelError> {
        let mut version = [0];
        self.fill(&mut version)?;
        if version[0] != VERSION {
            return Err(ChannelError::Version(version[0]));
        }
        let mut rest = [0; HEADER - 1];
        self.fill(&mut rest)?;
        let [kind, length @ ..] = rest;
        let length = u32::from_be_bytes(length);
        if length as usize > LONGEST_PAYLOAD {
            return Err(ChannelError::TooLong(length));
        }
        let mut payload = vec![0; length as usize];
        self.fill(&mut payload)?;
        M::decode(kind, &payload)
    }

    fn fill(&mut self, buffer: &mut [u8]) -> Result<(), ChannelError> {
        self.input
            .read_exact(buffer)
            .map_err(|error| match error.kind() {
                io::ErrorKind::UnexpectedEof => ChannelError::Closed,
                _ => ChannelError::Io(error),
            })
    }
}
