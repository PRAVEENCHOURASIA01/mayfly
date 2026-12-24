#![no_main]

use libfuzzer_sys::fuzz_target;
use mayfly_channel::bridges;

fuzz_target!(|bytes: &[u8]| {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return;
    };
    if let Ok(lines) = bridges::parse(text) {
        for line in lines {
            let written = line.to_string();
            assert!(!written.contains(['\n', '\r', '\0']));
            assert!(bridges::parse(&written).is_ok());
        }
    }
});
