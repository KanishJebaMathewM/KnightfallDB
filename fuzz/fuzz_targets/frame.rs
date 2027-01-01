#![no_main]

use knightfall_codec::CodecContext;
use knightfall_codec_fuzz::{limits, verify};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Some((&size, frame)) = data.split_first() {
        verify(frame, &CodecContext::v1(usize::from(size)), &limits());
    }
});
