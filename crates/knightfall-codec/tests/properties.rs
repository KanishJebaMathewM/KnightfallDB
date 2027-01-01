use knightfall_codec::{
    CodecContext, CodecError, CodecLimits, Resource, decode_binary, decode_chunk, encode_binary,
    encode_chunk, parse_frame, serialize_frame,
};

fn next(seed: &mut u32) -> u32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    *seed
}

#[test]
fn seeded_payload_and_budget_properties() {
    let configured = std::env::var("KNIGHTFALL_PROPERTY_SEED").ok();
    let seed = configured.as_deref().map_or(0x4b46_3145, |value| {
        value.parse::<u32>().expect("decimal u32 property seed")
    });
    let limits = CodecLimits::default();
    let mut rng = seed;
    let corpus = (0..=255).map(|byte| vec![byte]).chain((0..160).map(|case| {
        let size = (next(&mut rng) % 385) as usize;
        match case % 5 {
            0 => vec![0; size],
            1 => [0, 255, 254, 128].into_iter().cycle().take(size).collect(),
            2 => "KnightfallDB 🐎".repeat(case).into_bytes(),
            3 => vec![(next(&mut rng) >> 24) as u8; size],
            _ => (0..size).map(|_| (next(&mut rng) >> 24) as u8).collect(),
        }
    }));
    for (index, input) in std::iter::once(Vec::new()).chain(corpus).enumerate() {
        let diagnostic = format!("seed {seed}, case {index}, length {}", input.len());
        let context = CodecContext::v1(input.len());
        let chunk = encode_chunk(&input, &limits).expect(&diagnostic);
        let frame = encode_binary(&input, &limits).expect(&diagnostic);
        let snapshot = chunk.clone();
        assert_eq!(
            decode_chunk(&chunk, &limits).expect(&diagnostic),
            input,
            "{diagnostic}"
        );
        assert_eq!(
            serialize_frame(&chunk, &limits).expect(&diagnostic),
            frame,
            "{diagnostic}"
        );
        assert_eq!(
            parse_frame(&frame, &context, &limits).expect(&diagnostic),
            chunk,
            "{diagnostic}"
        );
        assert_eq!(
            decode_binary(&frame, &context, &limits).expect(&diagnostic),
            input,
            "{diagnostic}"
        );
        assert_eq!(
            encode_binary(&input, &limits).expect(&diagnostic),
            frame,
            "{diagnostic}"
        );
        if !input.is_empty() {
            let restricted = CodecLimits {
                max_output_bytes: input.len() - 1,
                ..limits
            };
            let error = CodecError::LimitExceeded(Resource::OutputBytes);
            assert_eq!(
                decode_binary(&frame, &context, &restricted),
                Err(error),
                "{diagnostic}"
            );
            assert_eq!(
                serialize_frame(&chunk, &restricted),
                Err(error),
                "{diagnostic}"
            );
        }
        assert_eq!(chunk, snapshot, "{diagnostic}");
    }
}
