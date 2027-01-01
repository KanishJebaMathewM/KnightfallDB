use knightfall_codec::{
    CodecContext, CodecError, CodecLimits, FrameError, NormalizedMove, Resource, decode_binary,
    encode_binary, encode_chunk, pack_move_word, parse_frame, serialize_frame, unpack_move_word,
};

fn hex(input: &str) -> Vec<u8> {
    assert_eq!(input.len() % 2, 0);
    input
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn both_reject(frame: &[u8], context: &CodecContext<'_>, limits: &CodecLimits, error: CodecError) {
    assert_eq!(parse_frame(frame, context, limits), Err(error));
    assert_eq!(decode_binary(frame, context, limits), Err(error));
}

fn pack_games(games: &[Vec<NormalizedMove>]) -> Vec<u8> {
    let mut frame = u32::try_from(games.len()).unwrap().to_le_bytes().to_vec();
    for moves in games {
        frame.extend(u16::try_from(moves.len()).unwrap().to_le_bytes());
        for &mv in moves {
            frame.extend(pack_move_word(mv).to_le_bytes());
        }
    }
    frame
}

#[test]
fn every_move_word() {
    let mut accepted = 0;
    let mut reserved = 0;
    let mut invalid_promotion = 0;
    for word in 0..=u16::MAX {
        let result = unpack_move_word(word);
        if word >= 32768 {
            assert_eq!(result, Err(CodecError::Frame(FrameError::ReservedMoveBit)));
            reserved += 1;
        } else if word / 4096 >= 5 {
            assert_eq!(
                result,
                Err(CodecError::Frame(FrameError::InvalidPromotion(
                    (word / 4096) as u8
                )))
            );
            invalid_promotion += 1;
        } else {
            let mv = result.unwrap();
            let expected = (
                (word % 64) as u8,
                ((word / 64) % 64) as u8,
                (word / 4096) as u8,
            );
            assert_eq!(mv.components(), expected);
            assert_eq!(pack_move_word(mv), word);
            accepted += 1;
        }
    }
    assert_eq!(
        (accepted, reserved, invalid_promotion),
        (20_480, 32_768, 12_288)
    );
}

#[test]
fn independently_generated_malformed_corpus() {
    let limits = CodecLimits::default();
    let mut cases = 0;
    for line in include_str!("../fixtures/malformed-frames-v1.txt")
        .lines()
        .filter(|line| !line.starts_with('#'))
    {
        let mut fields = line.split('|');
        let label = fields.next().unwrap();
        let context = CodecContext::v1(fields.next().unwrap().parse().unwrap());
        let frame = hex(fields.next().unwrap());
        let parse = parse_frame(&frame, &context, &limits).expect_err(label);
        let decode = decode_binary(&frame, &context, &limits).expect_err(label);
        assert_eq!(parse, decode, "{label}");
        cases += 1;
    }
    assert_eq!(cases, 17);
}

#[test]
fn structural_errors_and_limits() {
    let limits = CodecLimits::default();
    let context = CodecContext::v1(19);
    let payload = b"Hello KnightfallDB!";
    let frame = encode_binary(payload, &limits).unwrap();
    let chunk = encode_chunk(payload, &limits).unwrap();
    for end in 0..4 {
        both_reject(
            &frame[..end],
            &context,
            &limits,
            FrameError::TruncatedHeader.into(),
        );
    }
    both_reject(
        &[1, 0, 0, 0],
        &context,
        &limits,
        FrameError::ImpossibleGameCount.into(),
    );
    both_reject(
        &[2, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0],
        &context,
        &limits,
        FrameError::ImpossibleGameCount.into(),
    );
    both_reject(
        &frame[..frame.len() - 1],
        &context,
        &limits,
        FrameError::TruncatedGame.into(),
    );
    both_reject(&[0; 4], &context, &limits, CodecError::Truncated);
    both_reject(
        &frame,
        &CodecContext::v1(0),
        &limits,
        CodecError::TrailingData,
    );
    for (field, value, expected) in [
        (4, 0, FrameError::InvalidPlyCount(0)),
        (4, 257, FrameError::InvalidPlyCount(257)),
        (6, 0x8000, FrameError::ReservedMoveBit),
        (6, 0x7000, FrameError::InvalidPromotion(7)),
    ] {
        let mut frame = frame.clone();
        frame[field..field + 2].copy_from_slice(&u16::to_le_bytes(value));
        both_reject(&frame, &context, &limits, expected.into());
    }
    let mut additional_empty = frame.clone();
    additional_empty[..4].copy_from_slice(&2u32.to_le_bytes());
    additional_empty.extend([0, 0, 0, 0]);
    both_reject(
        &additional_empty,
        &context,
        &limits,
        FrameError::InvalidPlyCount(0).into(),
    );
    for (limited, resource) in [
        (
            CodecLimits {
                max_frame_bytes: frame.len() - 1,
                ..limits
            },
            Resource::FrameBytes,
        ),
        (
            CodecLimits {
                max_games: 0,
                ..limits
            },
            Resource::Games,
        ),
        (
            CodecLimits {
                max_moves: 1,
                ..limits
            },
            Resource::Moves,
        ),
        (
            CodecLimits {
                max_plies_per_game: 1,
                ..limits
            },
            Resource::PliesPerGame,
        ),
        (
            CodecLimits {
                max_encoded_bytes: 1,
                ..limits
            },
            Resource::EncodedBytes,
        ),
        (
            CodecLimits {
                max_output_bytes: 18,
                ..limits
            },
            Resource::OutputBytes,
        ),
        (
            CodecLimits {
                max_decode_work: 1,
                ..limits
            },
            Resource::DecodeWork,
        ),
    ] {
        let err = CodecError::LimitExceeded(resource);
        both_reject(&frame, &context, &limited, err);
        assert_eq!(serialize_frame(&chunk, &limited), Err(err));
        assert_eq!(encode_binary(payload, &limited), Err(err));
    }
    for (bad, error) in [
        (
            CodecContext {
                codec_id: 2,
                ..context
            },
            CodecError::UnsupportedCodec(2),
        ),
        (
            CodecContext {
                revision: 2,
                ..context
            },
            CodecError::UnsupportedRevision(2),
        ),
        (
            CodecContext {
                termination_profile: "unknown",
                ..context
            },
            CodecError::UnsupportedProfile,
        ),
    ] {
        both_reject(&frame, &bad, &limits, error);
    }
    both_reject(
        &frame,
        &CodecContext::v1(usize::MAX),
        &limits,
        CodecError::LimitExceeded(Resource::OutputBytes),
    );
    both_reject(
        &frame,
        &CodecContext::v1(usize::MAX),
        &CodecLimits {
            max_output_bytes: usize::MAX,
            ..limits
        },
        CodecError::ArithmeticOverflow,
    );
}

#[test]
fn semantic_failures_at_public_frame_boundaries() {
    let limits = CodecLimits::default();
    let input = b"Hello KnightfallDB!";
    let chunk = encode_chunk(input, &limits).unwrap();
    let mut bad = chunk.clone();
    let illegal = NormalizedMove::try_new(0, 0, 0).unwrap();
    bad.games[0][0] = illegal;
    let err = CodecError::InvalidMove(knightfall_chess::MoveError::IllegalMove(illegal));
    assert_eq!(serialize_frame(&bad, &limits), Err(err));
    both_reject(
        &pack_games(&bad.games),
        &CodecContext::v1(input.len()),
        &limits,
        err,
    );

    let mut bad = chunk.clone();
    // g2g3 is rank 16 in the standard position.
    bad.games[0][0] = NormalizedMove::try_new(14, 22, 0).unwrap();
    let err = CodecError::InvalidRank {
        rank: 16,
        capacity: 4,
    };
    assert_eq!(serialize_frame(&bad, &limits), Err(err));
    both_reject(
        &pack_games(&bad.games),
        &CodecContext::v1(input.len()),
        &limits,
        err,
    );

    let mut bad = chunk.clone();
    let second = bad.games[0].split_off(1);
    bad.games.push(second);
    both_reject(
        &pack_games(&bad.games),
        &CodecContext::v1(input.len()),
        &limits,
        CodecError::InvalidGameBoundary,
    );
    assert_eq!(
        serialize_frame(&bad, &limits),
        Err(CodecError::InvalidGameBoundary)
    );

    let mut bad = chunk.clone();
    bad.games[0].push(illegal);
    both_reject(
        &pack_games(&bad.games),
        &CodecContext::v1(input.len()),
        &limits,
        CodecError::TrailingData,
    );
    let mut bad = chunk;
    bad.games.push(vec![illegal]);
    both_reject(
        &pack_games(&bad.games),
        &CodecContext::v1(input.len()),
        &limits,
        CodecError::TrailingData,
    );
    let mut data = encode_binary(input, &limits).unwrap();
    data.extend([1, 2]);
    both_reject(
        &data,
        &CodecContext::v1(input.len()),
        &limits,
        CodecError::TrailingData,
    );

    let zeros = [0; 40];
    let mut bad = encode_chunk(&zeros, &limits).unwrap();
    assert!(bad.games.len() > 1);
    let following = bad.games.remove(1);
    bad.games[0].extend(following);
    let error = serialize_frame(&bad, &limits).unwrap_err();
    assert!(matches!(error, CodecError::TerminalGame(_)));
    both_reject(
        &pack_games(&bad.games),
        &CodecContext::v1(zeros.len()),
        &limits,
        error,
    );
}

#[test]
fn deterministic_truncations_and_mutations() {
    let limits = CodecLimits::default();
    let input = b"Hello KnightfallDB!";
    let context = CodecContext::v1(input.len());
    let frame = encode_binary(input, &limits).unwrap();
    for end in 0..frame.len() {
        assert!(
            decode_binary(&frame[..end], &context, &limits).is_err(),
            "end {end}"
        );
    }
    for bit in 0..frame.len() * 8 {
        let mut candidate = frame.clone();
        candidate[bit / 8] ^= 1 << (bit % 8);
        check_mutation(&candidate, &context, &limits);
    }
    for offset in (6..frame.len()).step_by(2) {
        let mut candidate = frame.clone();
        candidate.splice(offset..offset, [0, 0]);
        check_mutation(&candidate, &context, &limits);
        let mut candidate = frame.clone();
        candidate.drain(offset..offset + 2);
        check_mutation(&candidate, &context, &limits);
    }
    let multi_payload = [0; 100];
    let mut chunk = encode_chunk(&multi_payload, &limits).unwrap();
    chunk.games.reverse();
    check_mutation(
        &pack_games(&chunk.games),
        &CodecContext::v1(multi_payload.len()),
        &limits,
    );
    let multi_frame = encode_binary(&multi_payload, &limits).unwrap();
    assert_eq!(
        decode_binary(
            &multi_frame,
            &CodecContext::v1(multi_payload.len()),
            &limits
        )
        .unwrap(),
        multi_payload
    );

    let mut seed: u32 = 0x4b46_3144;
    for size in (0..=160).cycle().take(1024) {
        let buffer: Vec<_> = (0..size)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                seed as u8
            })
            .collect();
        check_mutation(&buffer, &CodecContext::v1(size % 11), &limits);
    }
}

fn check_mutation(bytes: &[u8], context: &CodecContext<'_>, limits: &CodecLimits) {
    match parse_frame(bytes, context, limits) {
        Ok(chunk) => {
            let output = decode_binary(bytes, context, limits).unwrap();
            assert_eq!(output.len(), context.payload_len);
            assert_eq!(serialize_frame(&chunk, limits).unwrap(), bytes);
            assert_eq!(encode_binary(&output, limits).unwrap(), bytes);
        }
        Err(error) => {
            assert_eq!(decode_binary(bytes, context, limits), Err(error));
        }
    }
}
