#![no_main]

use knightfall_format::{
    ArchiveLimits, inspect_reader,
    profile::{ArchiveKey, ProfileLimits, ProfileReader},
};
use libfuzzer_sys::fuzz_target;
use std::io::Cursor;

fuzz_target!(|data: &[u8]| {
    let limits = ProfileLimits {
        archive: ArchiveLimits {
            max_archive_bytes: 16 * 1024,
            max_payload_bytes: 8192,
            max_manifest_bytes: 1024,
            ..ArchiveLimits::default()
        },
        max_transformed_bytes: 2048,
        max_frame_bytes: 8192,
    };
    let _ = inspect_reader(&mut Cursor::new(data), &limits.archive);
    let key = ArchiveKey::from_bytes([0; 32]);
    for key in [None, Some(&key)] {
        if let Ok(mut reader) = ProfileReader::open(Cursor::new(data), key, &limits) {
            let _ = reader.verify();
        }
    }
});
