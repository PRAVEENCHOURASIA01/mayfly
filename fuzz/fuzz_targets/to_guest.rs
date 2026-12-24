#![no_main]

use libfuzzer_sys::fuzz_target;
use mayfly_channel::{FrameReader, Message, ToGuest};

fuzz_target!(|bytes: &[u8]| {
    let mut input = FrameReader::new(bytes);
    while let Ok(message) = input.read::<ToGuest>() {
        let (kind, payload) = message.encode();
        let again = ToGuest::decode(kind, &payload);
        assert_eq!(again.ok(), Some(message));
    }
});
