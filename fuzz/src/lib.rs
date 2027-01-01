use knightfall_codec::{
    CodecContext, CodecLimits, decode_binary, encode_binary, parse_frame, serialize_frame,
};

pub fn limits() -> CodecLimits {
    CodecLimits {
        max_input_bytes: 128,
        max_output_bytes: 256,
        max_frame_bytes: 8192,
        max_games: 32,
        max_moves: 2048,
        max_decode_work: 2048,
        max_encoded_bytes: 16384,
        ..CodecLimits::default()
    }
}

pub fn verify(frame: &[u8], context: &CodecContext<'_>, limits: &CodecLimits) {
    let parsed = parse_frame(frame, context, limits);
    let decoded = decode_binary(frame, context, limits);
    match parsed {
        Ok(chunk) => {
            let recovered = decoded.unwrap();
            assert_eq!(recovered.len(), context.payload_len);
            assert_eq!(serialize_frame(&chunk, limits).unwrap(), frame);
            if recovered.len() <= limits.max_input_bytes {
                assert_eq!(encode_binary(&recovered, limits).unwrap(), frame);
            }
        }
        Err(error) => assert_eq!(decoded, Err(error)),
    }
}

pub fn admitted<T>(result: Result<T, knightfall_codec::CodecError>) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(knightfall_codec::CodecError::LimitExceeded(_)) => None,
        Err(error) => panic!("{error}"),
    }
}
