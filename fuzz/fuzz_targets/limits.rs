#![no_main]

use knightfall_codec::{CodecContext, CodecError, Resource, decode_binary};
use knightfall_codec_fuzz::{limits, verify};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some((&[frame_cap, moves, output, size], frame)) = data.split_first_chunk::<4>() else {
        return;
    };
    let mut limits = limits();
    limits.max_frame_bytes = usize::from(frame_cap) * 16;
    limits.max_decode_work = usize::from(moves) * 8;
    limits.max_output_bytes = usize::from(output);
    let context = CodecContext::v1(usize::from(size));
    let result = decode_binary(frame, &context, &limits);
    if frame.len() > limits.max_frame_bytes {
        assert_eq!(result, Err(CodecError::LimitExceeded(Resource::FrameBytes)));
    } else if context.payload_len > limits.max_output_bytes {
        assert_eq!(
            result,
            Err(CodecError::LimitExceeded(Resource::OutputBytes))
        );
    }
    verify(frame, &context, &limits);
});
