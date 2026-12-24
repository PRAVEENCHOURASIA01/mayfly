use crate::{ChannelError, Text};

#[derive(Debug, Default)]
pub struct Writer(Vec<u8>);

impl Writer {
    pub fn byte(&mut self, value: u8) -> &mut Self {
        self.0.push(value);
        self
    }

    pub fn short(&mut self, value: u16) -> &mut Self {
        self.0.extend(value.to_be_bytes());
        self
    }

    pub fn long(&mut self, value: u64) -> &mut Self {
        self.0.extend(value.to_be_bytes());
        self
    }

    pub fn raw(&mut self, bytes: &[u8]) -> &mut Self {
        self.0.extend(bytes);
        self
    }

    pub fn text<const LIMIT: usize>(&mut self, text: &Text<LIMIT>) -> &mut Self {
        const { assert!(LIMIT <= u8::MAX as usize) };
        let bytes = text.as_str().as_bytes();
        self.byte(bytes.len() as u8).raw(bytes)
    }

    pub fn finish(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.0)
    }
}

#[derive(Debug)]
pub struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    pub fn new(payload: &'a [u8]) -> Self {
        Reader(payload)
    }

    pub fn take(&mut self, count: usize) -> Result<&'a [u8], ChannelError> {
        let (taken, rest) = self
            .0
            .split_at_checked(count)
            .ok_or(ChannelError::Malformed("a message ends too early"))?;
        self.0 = rest;
        Ok(taken)
    }

    pub fn array<const COUNT: usize>(&mut self) -> Result<[u8; COUNT], ChannelError> {
        let mut bytes = [0; COUNT];
        bytes.copy_from_slice(self.take(COUNT)?);
        Ok(bytes)
    }

    pub fn byte(&mut self) -> Result<u8, ChannelError> {
        self.array::<1>().map(|[byte]| byte)
    }

    pub fn short(&mut self) -> Result<u16, ChannelError> {
        self.array().map(u16::from_be_bytes)
    }

    pub fn long(&mut self) -> Result<u64, ChannelError> {
        self.array().map(u64::from_be_bytes)
    }

    pub fn flag(&mut self) -> Result<bool, ChannelError> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(ChannelError::Malformed("a flag is neither 0 nor 1")),
        }
    }

    pub fn text<const LIMIT: usize>(&mut self) -> Result<Text<LIMIT>, ChannelError> {
        let length = usize::from(self.byte()?);
        let bytes = self.take(length)?;
        let text = std::str::from_utf8(bytes)
            .map_err(|_| ChannelError::Malformed("a text is not printable"))?;
        Text::new(text)
    }

    pub fn rest(&mut self) -> &'a [u8] {
        std::mem::take(&mut self.0)
    }

    pub fn end(self) -> Result<(), ChannelError> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(ChannelError::Malformed("a message has extra bytes"))
        }
    }
}
