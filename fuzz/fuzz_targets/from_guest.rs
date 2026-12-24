#![no_main]

use libfuzzer_sys::fuzz_target;
use mayfly_channel::{FrameReader, FromGuest, Message};

fuzz_target!(|bytes: &[u8]| {
    let mut input = FrameReader::new(bytes);
    while let Ok(message) = input.read::<FromGuest>() {
        let (kind, payload) = message.encode();
        let again = FromGuest::decode(kind, &payload);
        assert_eq!(again.ok(), Some(message));
    }
});
