#![no_main]

use knightfall_codec::{
    CodecContext, decode_binary, decode_chunk, encode_binary, encode_chunk, serialize_frame,
};
use knightfall_codec_fuzz::{admitted, limits};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: &[u8]| {
    let limits = limits();
    if input.len() <= limits.max_input_bytes {
        let Some(chunk) = admitted(encode_chunk(input, &limits)) else {
            return;
        };
        assert_eq!(decode_chunk(&chunk, &limits).unwrap(), input);
        let Some(frame) = admitted(encode_binary(input, &limits)) else {
            return;
        };
        assert_eq!(serialize_frame(&chunk, &limits).unwrap(), frame);
        assert_eq!(
            decode_binary(&frame, &CodecContext::v1(input.len()), &limits).unwrap(),
            input
        );
    }
});
