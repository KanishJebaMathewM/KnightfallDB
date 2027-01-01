use knightfall_chess::{Game, GameOutcome, MoveError, Position, TerminationProfile};
use knightfall_codec::{
    CodecError, CodecLimits, EncodedChunk, GAME_PLY_LIMIT, NormalizedMove, Resource, decode_chunk,
    encode_chunk,
};

fn limits() -> CodecLimits {
    CodecLimits::default()
}

fn round_trip(input: &[u8]) -> EncodedChunk {
    let chunk = encode_chunk(input, &limits()).unwrap();
    assert_eq!(decode_chunk(&chunk, &limits()).unwrap(), input);
    assert_eq!(encode_chunk(input, &limits()).unwrap(), chunk);
    chunk
}

#[test]
fn arbitrary_binary_round_trips() {
    assert!(round_trip(&[]).games.is_empty());
    for value in 0..=255 {
        round_trip(&[value]);
    }
    round_trip(&(0..=255).collect::<Vec<_>>());
    round_trip(b"Hello KnightfallDB!");
    round_trip("Café ♞".as_bytes());
    round_trip(b"\0\xff\xfe\x80\0");
    round_trip(&[0xff; 1024]);
    // gzip stream for Hello KnightfallDB!, generated with mtime = 0.
    let compressed = include_bytes!("../fixtures/hello.gz.hex").trim_ascii();
    let compressed = compressed
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect::<Vec<_>>();
    round_trip(&compressed);
}

#[test]
fn standard_resets_and_forced_moves() {
    let mut seed: u32 = 0x4b46_3143;
    let input: Vec<_> = (0..2048)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as u8
        })
        .collect();
    let chunk = round_trip(&input);
    assert!(chunk.games.len() > 1);
    let mut forced = 0;
    let mut administrative = 0;
    for (index, moves) in chunk.games.iter().enumerate() {
        let mut game = Game::new(TerminationProfile::ExperimentalV1, GAME_PLY_LIMIT).unwrap();
        assert_eq!(game.position().legal_moves().unwrap().len(), 20);
        for &mv in moves {
            if game.position().legal_moves().unwrap().len() == 1 {
                forced += 1;
            }
            game.play(mv).unwrap();
        }
        if index + 1 < chunk.games.len() {
            assert_ne!(game.outcome(), GameOutcome::Ongoing);
        }
        if game.outcome() == GameOutcome::AdministrativePlyLimit {
            assert_eq!(moves.len(), 256);
            administrative += 1;
        }
    }
    assert!(forced > 0);
    assert!(administrative > 0);

    let mut missing_reset = chunk.clone();
    let first_cutoff = missing_reset
        .games
        .iter()
        .position(|moves| moves.len() == 256)
        .unwrap();
    let following = missing_reset.games.remove(first_cutoff + 1);
    missing_reset.games[first_cutoff].extend(following);
    assert!(matches!(
        decode_chunk(&missing_reset, &limits()),
        Err(CodecError::TerminalGame(_))
    ));
    let mut missing_game = chunk;
    missing_game.games.pop();
    assert_eq!(
        decode_chunk(&missing_game, &limits()),
        Err(CodecError::Truncated)
    );
}

#[test]
fn malformed_moves_and_boundaries() {
    let good = round_trip(b"Hello KnightfallDB!");
    let mut bad = good.clone();
    let illegal = NormalizedMove::try_new(0, 63, 0).unwrap();
    bad.games[0][0] = illegal;
    assert_eq!(
        decode_chunk(&bad, &limits()),
        Err(CodecError::InvalidMove(MoveError::IllegalMove(illegal)))
    );

    bad.games[0][0] = Position::initial().legal_moves().unwrap()[16];
    assert_eq!(
        decode_chunk(&bad, &limits()),
        Err(CodecError::InvalidRank {
            rank: 16,
            capacity: 4
        })
    );

    let mut bad = good.clone();
    bad.games[0].pop();
    assert_eq!(decode_chunk(&bad, &limits()), Err(CodecError::Truncated));

    let mut bad = good.clone();
    bad.games[0].push(illegal);
    assert_eq!(decode_chunk(&bad, &limits()), Err(CodecError::TrailingData));

    let mut bad = good.clone();
    bad.games.push(vec![illegal]);
    assert_eq!(decode_chunk(&bad, &limits()), Err(CodecError::TrailingData));

    let mut bad = good.clone();
    let remainder = bad.games[0].split_off(1);
    bad.games.insert(1, remainder);
    assert_eq!(
        decode_chunk(&bad, &limits()),
        Err(CodecError::InvalidGameBoundary)
    );
    bad.games.insert(1, Vec::new());
    assert_eq!(
        decode_chunk(&bad, &limits()),
        Err(CodecError::InvalidGameBoundary)
    );

    bad.games.clear();
    assert_eq!(decode_chunk(&bad, &limits()), Err(CodecError::Truncated));

    let mut bad = good.clone();
    bad.payload_len = 1000;
    assert_eq!(
        decode_chunk(&bad, &limits()),
        Err(CodecError::PayloadLengthMismatch)
    );
    bad.payload_len = 0;
    assert_eq!(decode_chunk(&bad, &limits()), Err(CodecError::TrailingData));

    // This independently generated fixture has two low padding bits.
    let mut candidate = encode_chunk(&[0, 255, 254, 128, 1], &limits()).unwrap();
    let moves = &mut candidate.games[0];
    let mut position = Position::initial();
    let last = moves.len() - 1;
    for &mv in &moves[..last] {
        position.play(mv).unwrap();
    }
    let choices = position.legal_moves().unwrap();
    let rank = choices.binary_search(&moves[last]).unwrap();
    moves[last] = choices[rank | 1];
    assert_eq!(
        decode_chunk(&candidate, &limits()),
        Err(CodecError::InvalidPadding)
    );
}

#[test]
fn metadata_and_limits() {
    let input = b"Hello KnightfallDB!";
    let good = round_trip(input);
    let cases = [
        (
            EncodedChunk {
                codec_id: 9,
                ..good.clone()
            },
            CodecError::UnsupportedCodec(9),
        ),
        (
            EncodedChunk {
                revision: 9,
                ..good.clone()
            },
            CodecError::UnsupportedRevision(9),
        ),
        (
            EncodedChunk {
                termination_profile: "other".into(),
                ..good.clone()
            },
            CodecError::UnsupportedProfile,
        ),
    ];
    for (chunk, error) in cases {
        assert_eq!(decode_chunk(&chunk, &limits()), Err(error));
    }
    let oversized = EncodedChunk {
        payload_len: usize::MAX,
        ..good.clone()
    };
    assert_eq!(
        decode_chunk(&oversized, &limits()),
        Err(CodecError::LimitExceeded(Resource::OutputBytes))
    );
    assert_eq!(
        decode_chunk(
            &oversized,
            &CodecLimits {
                max_output_bytes: usize::MAX,
                ..limits()
            }
        ),
        Err(CodecError::ArithmeticOverflow)
    );
    for (limited, resource) in [
        (
            CodecLimits {
                max_games: 0,
                ..limits()
            },
            Resource::Games,
        ),
        (
            CodecLimits {
                max_moves: 1,
                ..limits()
            },
            Resource::Moves,
        ),
        (
            CodecLimits {
                max_encoded_bytes: 1,
                ..limits()
            },
            Resource::EncodedBytes,
        ),
    ] {
        assert_eq!(
            encode_chunk(input, &limited),
            Err(CodecError::LimitExceeded(resource))
        );
        assert_eq!(
            decode_chunk(&good, &limited),
            Err(CodecError::LimitExceeded(resource))
        );
    }
    assert_eq!(
        encode_chunk(
            input,
            &CodecLimits {
                max_input_bytes: 1,
                ..limits()
            }
        ),
        Err(CodecError::LimitExceeded(Resource::InputBytes))
    );
    assert_eq!(
        decode_chunk(
            &good,
            &CodecLimits {
                max_decode_work: 1,
                ..limits()
            }
        ),
        Err(CodecError::LimitExceeded(Resource::DecodeWork))
    );
}
