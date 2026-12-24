use std::fmt;

use crate::ChannelError;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Text<const LIMIT: usize>(String);

impl<const LIMIT: usize> Text<LIMIT> {
    pub fn new(text: &str) -> Result<Self, ChannelError> {
        if text.len() > LIMIT {
            return Err(ChannelError::Malformed("a text is too long"));
        }
        if !text.bytes().all(is_printable) {
            return Err(ChannelError::Malformed("a text is not printable"));
        }
        Ok(Text(text.to_owned()))
    }

    pub fn cleaned(text: &str) -> Self {
        Text(
            text.chars()
                .filter(char::is_ascii)
                .filter(|letter| is_printable(*letter as u8))
                .take(LIMIT)
                .collect(),
        )
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<const LIMIT: usize> fmt::Display for Text<LIMIT> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn is_printable(byte: u8) -> bool {
    (0x20..=0x7e).contains(&byte)
}
