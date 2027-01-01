use std::{collections::BTreeMap, env, path::Path, process::Command};

use super::*;

#[test]
#[ignore = "requires the pinned external python-chess reference"]
fn python_chess_differential_lifecycle() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/reference_lifecycle.py");
    let python = env::var_os("KNIGHTFALL_TEST_PYTHON").unwrap_or_else(|| "python".into());
    let output = Command::new(python)
        .arg(script)
        .output()
        .expect("launch lifecycle reference");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let output = String::from_utf8(output.stdout).unwrap();
    let mut lines = output.lines();
    let proof: Vec<_> = lines.next().unwrap().split('\t').collect();
    let ["proof", bishop_cases, knight_cases] = proof.as_slice() else {
        panic!("missing elementary dead-position verification");
    };
    assert!(bishop_cases.parse::<usize>().unwrap() > 20_000);
    assert!(knight_cases.parse::<usize>().unwrap() > 10_000);

    let mut game = Game::default();
    let mut curated = 0;
    let mut replayed = 0;
    let mut complete = 0;
    let mut full_limit = 0;
    let mut endings = BTreeMap::new();

    for line in lines {
        let fields: Vec<_> = line.split('\t').collect();
        let [
            case,
            ply,
            limit,
            expected_fen,
            masks,
            rights,
            ep,
            count,
            outcome,
            next,
        ] = fields.as_slice()
        else {
            panic!("invalid lifecycle reference row: {line}");
        };
        let ply: u16 = ply.parse().unwrap();
        let limit: u16 = limit.parse().unwrap();
        let is_game = case.starts_with("game-");
        let mut fen_fields = expected_fen.rsplitn(3, ' ');
        let counters = fen_fields.next().unwrap();
        let clock = fen_fields.next().unwrap();
        let board_fen = fen_fields.next().unwrap();
        let clock = clock.parse::<u16>().unwrap();
        if ply == 0 {
            game = if is_game {
                assert_eq!(
                    *expected_fen,
                    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
                );
                Game::new(TerminationProfile::default(), limit).unwrap()
            } else {
                // The adapter accepts clocks only through 100. Seed the game clock separately.
                let position = fen(&format!("{board_fen} {} {counters}", clock.min(100)));
                from_position(position, clock, limit)
            };
        }

        let identity = game.position().repetition_identity();
        let expected_masks: Vec<u64> = masks
            .split(',')
            .map(|field| field.parse().unwrap())
            .collect();
        let expected_ep = if *ep == "-" {
            None
        } else {
            Some(ep.parse::<u8>().unwrap())
        };
        let expected_flags = ["K", "Q", "k", "q"].iter().enumerate().fold(
            u8::from(board_fen.contains(" b ")),
            |flags, (bit, symbol)| flags | (u8::from(rights.contains(symbol)) << (bit + 1)),
        );
        assert_eq!(identity.pieces, expected_masks[..6], "{case}/{ply} pieces");
        assert_eq!(identity.white, expected_masks[6], "{case}/{ply} color");
        assert_eq!(
            identity.side_and_rights, expected_flags,
            "{case}/{ply} turn and rights"
        );
        assert_eq!(
            identity.legal_en_passant, expected_ep,
            "{case}/{ply} legal EP"
        );
        assert_eq!(game.plies(), ply, "{case} elapsed plies");
        assert_eq!(
            game.history().len(),
            usize::from(ply),
            "{case} history length"
        );
        assert_eq!(game.halfmove_clock(), clock, "{case}/{ply} halfmove clock");
        assert_eq!(
            game.repetitions(),
            count.parse::<u16>().unwrap(),
            "{case}/{ply} repetition"
        );
        assert_eq!(
            format!("{:?}", game.outcome()),
            *outcome,
            "{case}/{ply} {expected_fen}"
        );
        assert!(game.occurrences.len() <= usize::from(ply) + 1);
        assert_eq!(game.occurrences.values().sum::<u16>(), ply + 1);

        if is_game {
            replayed += 1;
        } else {
            curated += 1;
        }
        if !next.is_empty() {
            game.play(mv(next))
                .unwrap_or_else(|error| panic!("{case}/{ply} {next}: {error}"));
            assert_eq!(game.history().last(), Some(&mv(next)));
        } else if is_game {
            assert_ne!(game.outcome(), GameOutcome::Ongoing, "{case}");
            *endings.entry(*outcome).or_insert(0) += 1;
            complete += 1;
            if ply == MAX_GAME_PLIES {
                assert_eq!(game.outcome(), GameOutcome::AdministrativePlyLimit);
                let snapshot = game.clone();
                let legal = game.position().legal_moves().unwrap()[0];
                assert_eq!(
                    game.play(legal),
                    Err(GameError::Terminated(GameOutcome::AdministrativePlyLimit))
                );
                assert_eq!(game, snapshot);
                full_limit += 1;
            }
        }
    }

    assert_eq!(complete, 67);
    assert!(replayed > 10_000);
    assert!(curated >= 30);
    assert!(full_limit > 0);
    println!(
        "Compared {curated} curated snapshots and {replayed} snapshots across {complete} complete histories.          Endings: {endings:?}. Reached ply 256 in {full_limit} histories.          Independent mate search checked {bishop_cases} bishop and {knight_cases} knight placements."
    );
}
