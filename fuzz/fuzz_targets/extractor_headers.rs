#![no_main]

use libfuzzer_sys::fuzz_target;
use metadata_tui::extractor::registry;

// Every registered extractor's header matcher must be panic-free on any bytes.
// This covers signature checks before parsing ever starts.
fuzz_target!(|data: &[u8]| {
    for extractor in registry() {
        let _ = extractor.match_header(data);
    }
});
