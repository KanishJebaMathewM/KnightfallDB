#![no_main]

use knightfall_codec::{CodecLimits, encode_binary};
use knightfall_format::{
    FOOTER_MAGIC, MAGIC, MIN_CHUNK_LEN,
    profile::{ProfileLimits, ProfileReader},
};
use libfuzzer_sys::fuzz_target;
use std::io::Cursor;

fuzz_target!(|data: &[u8]| {
    let Some((&[expected, level], compressed)) = data.split_first_chunk::<2>() else {
        return;
    };
    if expected == 0 || compressed.is_empty() || compressed.len() > 256 {
        return;
    }
    // Keep frame and container fields valid so mutations reach the bounded Zstandard reader.
    let frame = encode_binary(compressed, &CodecLimits::default()).unwrap();
    let mut header = [0; 72];
    header[..8].copy_from_slice(MAGIC);
    header[8..16].copy_from_slice(&[2, 0, 1, 0, 1, 0, 1, 0]);
    header[16] = expected;
    header[24..28].copy_from_slice(&MIN_CHUNK_LEN.to_le_bytes());
    header[28] = 1;
    header[32] = 1;
    header[34] = level;

    let mut entry = [0; 72];
    entry[8] = 72;
    entry[16] = expected;
    let length = (compressed.len() as u32).to_le_bytes();
    entry[20..24].copy_from_slice(&length);
    entry[24..28].copy_from_slice(&length);
    entry[28..32].copy_from_slice(&(frame.len() as u32).to_le_bytes());
    entry[36] = 1;
    entry[40..].copy_from_slice(blake3::hash(&frame).as_bytes());
    let mut footer = [0; 56];
    footer[..8].copy_from_slice(FOOTER_MAGIC);
    footer[8..16].copy_from_slice(&(72 + frame.len() as u64).to_le_bytes());
    footer[16] = 72;
    let mut hash = blake3::Hasher::new();
    hash.update(b"KFDB2 manifest");
    hash.update(&header);
    hash.update(&entry);
    hash.update(&footer[..24]);
    footer[24..].copy_from_slice(hash.finalize().as_bytes());
    let data = [&header[..], &frame, &entry, &footer].concat();
    if let Ok(mut reader) = ProfileReader::open(Cursor::new(data), None, &ProfileLimits::default())
    {
        if let Ok(payload) = reader.decode_chunk(0) {
            assert_eq!(payload.len(), usize::from(expected));
        }
    }
});
