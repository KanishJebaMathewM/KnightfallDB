#![no_main]

use knightfall_codec::{CodecContext, CodecError, TERMINATION_PROFILE, decode_binary};
use knightfall_codec_fuzz::{limits, verify};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some((&[size, id, revision, profile], frame)) = data.split_first_chunk::<4>() else {
        return;
    };
    let context = CodecContext {
        codec_id: u16::from(id),
        revision: u16::from(revision),
        termination_profile: if profile == 1 {
            TERMINATION_PROFILE
        } else {
            "unsupported"
        },
        payload_len: usize::from(size),
    };
    let limits = limits();
    if frame.len() <= limits.max_frame_bytes {
        let result = decode_binary(frame, &context, &limits);
        if id != 1 {
            assert_eq!(result, Err(CodecError::UnsupportedCodec(u16::from(id))));
        } else if revision != 1 {
            assert_eq!(
                result,
                Err(CodecError::UnsupportedRevision(u16::from(revision)))
            );
        } else if profile != 1 {
            assert_eq!(result, Err(CodecError::UnsupportedProfile));
        } else {
            verify(frame, &context, &limits);
        }
    }
});
