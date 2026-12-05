#![no_main]

use libfuzzer_sys::fuzz_target;
use metadata_tui::identify::identify;

// Fuzz magic-byte identification with arbitrary headers and extensions.
// The detector must never panic or slice out of bounds on hostile input.
fuzz_target!(|data: &[u8]| {
    let _ = identify(data, None);
    let _ = identify(data, Some("jpg"));
    let _ = identify(data, Some("txt"));
});
