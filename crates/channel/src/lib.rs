pub mod bridges;
mod frame;
mod message;
mod text;
mod wire;

pub use frame::{FrameReader, HEADER, LONGEST_PAYLOAD, VERSION, write_frame};
pub use message::{
    Circuit, ExportRefusal, FromGuest, GuestPath, Health, MOST_RELAYS, Probe, Relay, Reply, Role,
    ToGuest,
};
pub use text::Text;

use std::io;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ChannelError {
    #[error("the channel closed")]
    Closed,
    #[error("the channel failed: {0}")]
    Io(#[from] io::Error),
    #[error("protocol version {0} is not supported")]
    Version(u8),
    #[error("a message of {0} bytes is over the limit")]
    TooLong(u32),
    #[error("message kind {0} is unknown")]
    Kind(u8),
    #[error("a message is malformed: {0}")]
    Malformed(&'static str),
}

pub trait Message: Sized {
    fn encode(&self) -> (u8, Vec<u8>);
    fn decode(kind: u8, payload: &[u8]) -> Result<Self, ChannelError>;
}
