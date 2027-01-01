#![no_main]

use knightfall_codec::{CodecContext, encode_binary};
use knightfall_codec_fuzz::{admitted, limits, verify};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some((&[offset, change], input)) = data.split_first_chunk::<2>() else {
        return;
    };
    let limits = limits();
    let input = &input[..input.len().min(limits.max_input_bytes)];
    let Some(mut frame) = admitted(encode_binary(input, &limits)) else {
        return;
    };
    let index = usize::from(offset) % frame.len();
    if change == 0 {
        frame.truncate(index);
    } else {
        frame[index] ^= change;
    }
    verify(&frame, &CodecContext::v1(input.len()), &limits);
});
