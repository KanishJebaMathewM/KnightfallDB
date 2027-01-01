use std::{env, path::Path, process::Command};

use super::*;

const POSITIONS: &str = include_str!("../fixtures/positions.txt");

pub(crate) fn fixture(name: &str) -> Position {
    let fen = POSITIONS
        .lines()
        .filter_map(|line| line.split_once('|'))
        .find_map(|(key, fen)| (key == name).then_some(fen))
        .unwrap_or_else(|| panic!("missing fixture {name}"));
    Position(Board::from_fen(fen, false).unwrap())
}

pub(crate) fn mv(uci: &str) -> NormalizedMove {
    let library: Move = uci.parse().unwrap();
    NormalizedMove::try_new(
        library.from as u8,
        library.to as u8,
        match library.promotion {
            None => 0,
            Some(Piece::Knight) => 1,
            Some(Piece::Bishop) => 2,
            Some(Piece::Rook) => 3,
            Some(Piece::Queen) => 4,
            Some(other) => panic!("unexpected promotion {other:?}"),
        },
    )
    .unwrap()
}

fn play_line(position: &mut Position, moves: &str) {
    for uci in moves.split_whitespace() {
        position
            .play(mv(uci))
            .unwrap_or_else(|error| panic!("{uci}: {error}"));
    }
}

fn assert_legal(position: &Position, uci: &str) {
    let mv = mv(uci);
    assert!(position.legal_moves().unwrap().contains(&mv), "{uci}");
    position.validate_move(mv).unwrap();
    assert!(position.clone().play(mv).is_ok(), "{uci}");
}

fn assert_illegal(position: &Position, uci: &str) {
    let mv = mv(uci);
    assert!(!position.legal_moves().unwrap().contains(&mv), "{uci}");
    assert_eq!(position.validate_move(mv), Err(MoveError::IllegalMove(mv)));
    let mut attempt = position.clone();
    assert_eq!(attempt.play(mv), Err(MoveError::IllegalMove(mv)));
    assert_eq!(&attempt, position);
}

#[test]
fn initial_position_has_the_complete_stable_order() {
    let position = Position::initial();
    assert_eq!(position, fixture("initial"));
    let expected: Vec<_> = include_str!("../fixtures/initial-order.txt")
        .split_whitespace()
        .map(mv)
        .collect();
    assert_eq!(expected.len(), 20);
    assert_eq!(position.legal_moves().unwrap(), expected);
    assert_eq!(position.legal_moves().unwrap(), expected);
    assert_eq!(mv("a1h8").components(), (0, 63, 0));
    assert_eq!(mv("h1a8").components(), (7, 56, 0));
    for uci in ["a2a3", "a2a4", "b1a3", "b1c3"] {
        assert_legal(&position, uci);
    }
    for uci in ["a2a5", "a2b3", "b1b3", "a1a1", "e7e5"] {
        assert_illegal(&position, uci);
    }
}

#[test]
fn capture_and_check_evasions_follow_board_state() {
    let mut position = fixture("capture");
    assert_legal(&position, "e4d5");
    position.play(mv("e4d5")).unwrap();
    assert_eq!(position.0.piece_on(Square::D5), Some(Piece::Pawn));
    assert!(position.0.colors(cozy_chess::Color::White).has(Square::D5));
    assert_eq!(position.0.piece_on(Square::E4), None);
    assert!(!position.0.colors(cozy_chess::Color::Black).has(Square::D5));

    let check = fixture("check");
    assert_eq!(check.0.checkers().len(), 1);
    assert_legal(&check, "e1d1");
    assert_illegal(&check, "e1e2");

    let pin = fixture("pin");
    assert_legal(&pin, "e2e8");
    assert_illegal(&pin, "e2f2");

    let double = fixture("double-check");
    assert_eq!(double.0.checkers().len(), 2);
    assert!(
        double
            .legal_moves()
            .unwrap()
            .iter()
            .all(|mv| mv.from == Square::E1 as u8)
    );
    assert_legal(&double, "e1f1");
}

#[test]
fn castles_use_king_destinations_and_respect_attacks_and_rights() {
    for (name, kingside, queenside, raw_k, raw_q, rook_k, rook_q) in [
        (
            "white-castles",
            "e1g1",
            "e1c1",
            "e1h1",
            "e1a1",
            Square::F1,
            Square::D1,
        ),
        (
            "black-castles",
            "e8g8",
            "e8c8",
            "e8h8",
            "e8a8",
            Square::F8,
            Square::D8,
        ),
    ] {
        let position = fixture(name);
        for (uci, rook_to) in [(kingside, rook_k), (queenside, rook_q)] {
            assert_legal(&position, uci);
            let mut played = position.clone();
            played.play(mv(uci)).unwrap();
            assert_eq!(
                played.0.piece_on(Square::index(mv(uci).to.into())),
                Some(Piece::King)
            );
            assert_eq!(played.0.piece_on(rook_to), Some(Piece::Rook));
        }
        assert_illegal(&position, raw_k);
        assert_illegal(&position, raw_q);
    }
    let attacked = fixture("attacked-castle");
    assert_illegal(&attacked, "e1g1");
    assert_legal(&attacked, "e1c1");

    let mut lost = fixture("white-castles");
    play_line(&mut lost, "h1h2 e8e7 h2h1 e7e8");
    assert_illegal(&lost, "e1g1");
    assert_legal(&lost, "e1c1");
    play_line(&mut lost, "e1e2 e8e7 e2e1 e7e8");
    assert_illegal(&lost, "e1c1");
}

#[test]
fn en_passant_captures_expires_and_respects_pins() {
    let initial = fixture("en-passant");
    assert_legal(&initial, "e5d6");
    let mut capture = initial.clone();
    capture.play(mv("e5d6")).unwrap();
    assert_eq!(capture.0.piece_on(Square::D5), None);
    assert_eq!(capture.0.piece_on(Square::D6), Some(Piece::Pawn));

    let mut expired = initial;
    play_line(&mut expired, "e1f1 e8f8");
    assert_illegal(&expired, "e5d6");
    assert_illegal(&fixture("pinned-en-passant"), "e5d6");
}

#[test]
fn all_promotions_and_capture_promotions_are_distinct() {
    for (position, advance, capture) in [
        (fixture("white-promotions"), "g7g8", "g7h8"),
        (fixture("black-promotions"), "b2b1", "b2a1"),
    ] {
        for path in [advance, capture] {
            assert_illegal(&position, path);
            for (suffix, piece) in [
                ('n', Piece::Knight),
                ('b', Piece::Bishop),
                ('r', Piece::Rook),
                ('q', Piece::Queen),
            ] {
                let uci = format!("{path}{suffix}");
                assert_legal(&position, &uci);
                let mut promoted = position.clone();
                promoted.play(mv(&uci)).unwrap();
                assert_eq!(
                    promoted.0.piece_on(Square::index(mv(&uci).to.into())),
                    Some(piece)
                );
            }
        }
    }
}

#[test]
fn checkmate_stalemate_and_dead_positions_have_distinct_inputs() {
    let mate = fixture("mate");
    assert!(mate.legal_moves().unwrap().is_empty());
    assert!(!mate.0.checkers().is_empty());
    let stalemate = fixture("stalemate");
    assert!(stalemate.legal_moves().unwrap().is_empty());
    assert!(stalemate.0.checkers().is_empty());
    assert!(!fixture("bare-kings").legal_moves().unwrap().is_empty());
}

#[test]
fn invalid_fields_and_duplicate_moves_are_rejected() {
    for (from, to) in [(64, 0), (0, 64), (255, 255)] {
        assert_eq!(
            NormalizedMove::try_new(from, to, 0),
            Err(MoveError::InvalidSquare { from, to })
        );
    }
    for code in [5, 255] {
        assert_eq!(
            NormalizedMove::try_new(0, 63, code),
            Err(MoveError::InvalidPromotion(code))
        );
    }
    let mut destinations = Square::E4.bitboard();
    assert_eq!(
        merge_targets(
            &mut destinations,
            Square::E3.bitboard() | Square::E4.bitboard(),
            Square::E2,
            true
        ),
        Err(MoveError::DuplicateMove(mv("e2e4")))
    );
    assert_eq!(destinations, Square::E4.bitboard());
}

#[test]
fn legal_library_moves_round_trip_in_every_fixture() {
    for (name, _) in POSITIONS.lines().map(|line| line.split_once('|').unwrap()) {
        let position = fixture(name);
        let mut count = 0;
        position.0.generate_moves(|moves| {
            for library_move in moves {
                let canonical = position.normalize(library_move).unwrap();
                assert_eq!(
                    position.to_library(canonical).unwrap(),
                    library_move,
                    "{name}"
                );
                count += 1;
            }
            false
        });
        assert_eq!(position.legal_moves().unwrap().len(), count, "{name}");
    }
}

fn perft(position: &Position, depth: u8) -> u64 {
    if depth == 0 {
        return 1;
    }
    let legal = position.legal_moves().unwrap();
    if depth == 1 {
        return legal.len() as u64;
    }
    legal
        .into_iter()
        .map(|mv| {
            let mut child = position.clone();
            child.play(mv).unwrap();
            perft(&child, depth - 1)
        })
        .sum()
}

#[test]
fn perft_matches_published_initial_and_kiwipete_counts() {
    for (case, counts) in [
        ("initial", &[20, 400, 8_902, 197_281][..]),
        ("kiwipete", &[48, 2_039, 97_862][..]),
    ] {
        let position = fixture(case);
        for (index, &count) in counts.iter().enumerate() {
            let depth = u8::try_from(index + 1).unwrap();
            assert_eq!(perft(&position, depth), count, "{case} depth {depth}");
        }
    }
}

#[test]
#[ignore = "requires the pinned external python-chess reference"]
fn python_chess_differential() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/reference_moves.py");
    let python = env::var_os("KNIGHTFALL_TEST_PYTHON").unwrap_or_else(|| "python".into());
    let output = Command::new(python)
        .arg(script)
        .output()
        .expect("launch reference generator");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let mut replay = Position::initial();
    let mut curated = 0;
    let mut histories = 0;
    let mut replayed = 0;
    for line in String::from_utf8(output.stdout).unwrap().lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [case, fen, next, expected] = fields.as_slice() else {
            panic!("invalid reference row: {line}");
        };
        let expected: Vec<_> = expected
            .split_whitespace()
            .map(|triple| {
                let fields: Vec<u8> = triple
                    .split(',')
                    .map(|field| field.parse().unwrap())
                    .collect();
                assert_eq!(fields.len(), 3);
                NormalizedMove::try_new(fields[0], fields[1], fields[2]).unwrap()
            })
            .collect();
        let from_fen = Position(
            Board::from_fen(fen, false).unwrap_or_else(|error| panic!("{case}: {error:?}")),
        );
        assert_eq!(
            from_fen.legal_moves().unwrap(),
            expected,
            "{case} FEN {fen}"
        );
        if let Some((_, ply)) = case.split_once('/') {
            if ply == "0" {
                histories += 1;
                replay = Position::initial();
            }
            assert_eq!(
                replay.legal_moves().unwrap(),
                expected,
                "{case} replay {fen}"
            );
            replayed += 1;
            if !next.is_empty() {
                replay
                    .play(mv(next))
                    .unwrap_or_else(|error| panic!("{case}: {error}"));
            }
        } else {
            curated += 1;
        }
    }
    assert_eq!(curated, POSITIONS.lines().count());
    assert_eq!(histories, 24);
    assert!(replayed > 2_000);
    println!(
        "Compared {curated} curated positions and {replayed} positions in {histories} histories"
    );
}
