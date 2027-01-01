use super::*;
use crate::tests::{fixture, mv};

fn fen(value: &str) -> Position {
    Position(Board::from_fen(value, false).unwrap_or_else(|error| panic!("{value}: {error:?}")))
}

fn from_position(position: Position, halfmove_clock: u16, ply_limit: u16) -> Game {
    let mut game = Game::new(TerminationProfile::ExperimentalV1, ply_limit).unwrap();
    game.occurrences.clear();
    game.occurrences.insert(position.repetition_identity(), 1);
    game.outcome = game.adjudicate(&position, 0, halfmove_clock, 1);
    game.position = position;
    game.halfmove_clock = halfmove_clock;
    game
}

fn play_line(game: &mut Game, line: &str) {
    for uci in line.split_whitespace() {
        game.play(mv(uci))
            .unwrap_or_else(|error| panic!("{uci}: {error}"));
    }
}

#[test]
fn initial_invariants_rejection_and_reset() {
    let mut game = Game::default();
    assert_eq!(game.position(), &Position::initial());
    assert!(game.history().is_empty());
    assert_eq!(game.plies(), 0);
    assert_eq!(game.halfmove_clock(), 0);
    assert_eq!(game.repetitions(), 1);
    assert_eq!(game.occurrences.len(), 1);
    assert_eq!(game.outcome(), GameOutcome::Ongoing);
    assert_eq!(game.ply_limit(), 256);
    assert_eq!(game.profile().id(), "kf-experimental-termination-v1");

    play_line(&mut game, "g1f3 g8f6 f3g1 f6g8");
    let snapshot = game.clone();
    let illegal = mv("e2e5");
    assert_eq!(
        game.play(illegal),
        Err(GameError::Move(MoveError::IllegalMove(illegal)))
    );
    assert_eq!(game, snapshot);
    game.reset();
    assert_eq!(game, Game::default());
}

#[test]
fn nonconsecutive_occurrences_and_deterministic_replay() {
    let mut game = Game::default();
    let cycle = "g1f3 g8f6 f3g1 f6g8";
    for occurrence in 2..=5 {
        assert_eq!(game.play(mv("g1f3")).unwrap(), GameOutcome::Ongoing);
        assert_ne!(
            game.position().repetition_identity(),
            Position::initial().repetition_identity()
        );
        play_line(&mut game, "g8f6 f3g1 f6g8");
        assert_eq!(game.repetitions(), occurrence);
        assert_eq!(
            game.outcome(),
            if occurrence == 5 {
                GameOutcome::FivefoldRepetition
            } else {
                GameOutcome::Ongoing
            }
        );
    }
    assert_eq!(game.occurrences.len(), 4);
    assert_eq!(game.halfmove_clock(), 16);
    assert_eq!(
        game.history(),
        cycle
            .split_whitespace()
            .map(mv)
            .cycle()
            .take(16)
            .collect::<Vec<_>>()
    );
    let mut replay = Game::default();
    for &played in game.history() {
        replay.play(played).unwrap();
    }
    assert_eq!(game, replay);
    assert_eq!(
        game.play(mv("g1f3")),
        Err(GameError::Terminated(GameOutcome::FivefoldRepetition))
    );
    assert_eq!(game, replay);
    game.reset();
    assert_eq!(game, Game::default());
}

#[test]
fn identity_uses_placement_color_turn_and_castling_but_ignores_counters() {
    let original = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1";
    let key = |value: &str| fen(value).repetition_identity();
    let initial = key(original);
    assert_eq!(initial, key(&original.replace("0 1", "93 47")));
    assert_ne!(initial, key(&original.replace(" w ", " b ")));
    assert_ne!(initial, key(&original.replace("KQkq", "Qkq")));
    assert_ne!(
        key("4k3/8/8/3pP3/8/8/8/4K3 w - - 0 1"),
        key("4k3/8/8/3Pp3/8/8/8/4K3 w - - 0 1")
    );
    assert_ne!(
        key("4k3/8/8/3pP3/8/8/8/4K3 w - - 0 1"),
        key("4k3/8/8/2p1P3/8/8/8/4K3 w - - 0 1")
    );

    let mut game = from_position(fixture("white-castles"), 0, MAX_GAME_PLIES);
    play_line(&mut game, "h1h2 e8e7 h2h1 e7e8");
    assert_eq!(game.repetitions(), 1);
}

#[test]
fn identity_includes_only_legal_en_passant_targets() {
    for (value, expected) in [
        ("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 2", Some(Square::D6)),
        ("4k3/8/8/8/3Pp3/8/8/4K3 b - d3 0 1", Some(Square::D3)),
        ("4k3/8/8/3p4/8/8/8/4K3 w - d6 0 2", None),
        ("k3r3/8/8/3pP3/8/8/8/4K3 w - d6 0 2", None),
        ("4k3/8/8/r4pPK/8/8/8/8 w - f6 0 2", None),
        ("k3r3/8/8/2PpP3/8/8/8/4K3 w - d6 0 2", Some(Square::D6)),
    ] {
        let identity = fen(value).repetition_identity();
        assert_eq!(
            identity.legal_en_passant,
            expected.map(|square| square as u8),
            "{value}"
        );
        let no_ep = value
            .split_whitespace()
            .enumerate()
            .map(|(field, token)| if field == 3 { "-" } else { token })
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(
            identity == fen(&no_ep).repetition_identity(),
            expected.is_none(),
            "{value}"
        );
    }
}

#[test]
fn clock_boundaries_use_the_full_game_policy() {
    for start in [98, 99, 100, 148, 149] {
        let mut game = from_position(fixture("initial"), start, MAX_GAME_PLIES);
        let expected = if start == 149 {
            GameOutcome::SeventyFiveMoveDraw
        } else {
            GameOutcome::Ongoing
        };
        assert_eq!(game.play(mv("g1f3")).unwrap(), expected);
        assert_eq!(game.halfmove_clock(), start + 1);
    }
    let mut overflowing = from_position(fixture("initial"), 0, MAX_GAME_PLIES);
    overflowing.halfmove_clock = u16::MAX;
    let snapshot = overflowing.clone();
    assert_eq!(
        overflowing.play(mv("g1f3")),
        Err(GameError::CounterOverflow)
    );
    assert_eq!(overflowing, snapshot);
}

#[test]
fn clock_resets_for_pawns_captures_en_passant_and_promotions() {
    for (position, uci, expected) in [
        (fixture("initial"), "e2e4", 0),
        (fixture("capture"), "e4d5", 0),
        (fen("4k3/8/8/8/8/p7/8/R3K3 w - - 0 1"), "a1a3", 0),
        (fixture("en-passant"), "e5d6", 0),
        (fixture("white-promotions"), "g7g8n", 0),
        (fixture("white-promotions"), "g7h8q", 0),
        (fixture("white-castles"), "e1g1", 100),
        (fixture("black-castles"), "e8c8", 100),
    ] {
        let mut game = from_position(position, 99, MAX_GAME_PLIES);
        game.play(mv(uci)).unwrap();
        assert_eq!(game.halfmove_clock(), expected, "{uci}");
        assert_eq!(game.history(), &[mv(uci)]);
    }
}

#[test]
fn mate_and_stalemate_are_adjudicated_after_legal_moves() {
    let mut game = Game::default();
    play_line(&mut game, "f2f3 e7e5 g2g4 d8h4");
    assert_eq!(game.outcome(), GameOutcome::Checkmate);

    let mut game = from_position(fen("7k/4Q3/6K1/8/8/8/8/8 w - - 0 1"), 0, MAX_GAME_PLIES);
    assert_eq!(game.play(mv("e7f7")).unwrap(), GameOutcome::Stalemate);
}

#[test]
fn proven_dead_classes_and_cooperative_checkmate() {
    for value in [
        "4k3/8/8/8/8/8/8/4K3 w - - 0 1",
        "4k3/8/8/8/8/2B5/8/4K3 w - - 0 1",
        "4k3/8/2n5/8/8/8/8/4K3 b - - 0 1",
    ] {
        assert_eq!(
            from_position(fen(value), 0, MAX_GAME_PLIES).outcome(),
            GameOutcome::ProvenDeadPosition
        );
    }
    let mut game = from_position(fen("4k3/8/8/8/8/8/4r3/4K3 w - - 0 1"), 149, 1);
    assert_eq!(
        game.play(mv("e1e2")).unwrap(),
        GameOutcome::ProvenDeadPosition
    );
    assert_eq!(game.halfmove_clock(), 0);

    let mut game = from_position(fen("k7/2K5/2N5/3N4/8/8/8/8 w - - 0 1"), 0, MAX_GAME_PLIES);
    assert_eq!(game.outcome(), GameOutcome::Ongoing);
    assert_eq!(game.play(mv("d5b6")).unwrap(), GameOutcome::Checkmate);

    // Same-colored bishops (dead), and a locked pawn wall (dead): outside this proof profile.
    for value in [
        "4k3/8/2b5/8/8/8/6B1/4K3 w - - 0 1",
        "4k3/8/p1p1p1p1/PpPpPpPp/1P1P1P1P/8/8/4K3 w - - 0 1",
    ] {
        assert_eq!(
            from_position(fen(value), 0, MAX_GAME_PLIES).outcome(),
            GameOutcome::Ongoing,
            "{value}"
        );
    }
}

#[test]
fn precedence_applies_to_overlapping_conditions() {
    for (value, uci, expected) in [
        (
            "7k/5Q2/6K1/8/8/8/8/8 w - - 0 1",
            "f7g7",
            GameOutcome::Checkmate,
        ),
        (
            "7k/4Q3/6K1/8/8/8/8/8 w - - 0 1",
            "e7f7",
            GameOutcome::Stalemate,
        ),
        (
            "4k3/8/8/8/8/8/4r3/4K3 w - - 0 1",
            "e1e2",
            GameOutcome::ProvenDeadPosition,
        ),
        (
            "4k3/8/8/8/8/8/8/4K2R w - - 0 1",
            "h1h2",
            GameOutcome::FivefoldRepetition,
        ),
    ] {
        let mut game = from_position(fen(value), 149, 1);
        let mut next = game.position().clone();
        next.play(mv(uci)).unwrap();
        // Seed the destination count to exercise overlapping checks directly.
        game.occurrences.insert(next.repetition_identity(), 4);
        assert_eq!(game.play(mv(uci)).unwrap(), expected);
    }
    let mut game = from_position(fixture("initial"), 149, 1);
    assert_eq!(
        game.play(mv("g1f3")).unwrap(),
        GameOutcome::SeventyFiveMoveDraw
    );
}

#[test]
fn configurable_limit_is_checked_and_preserved_across_reset() {
    for limit in [0, 257, u16::MAX] {
        assert_eq!(
            Game::new(TerminationProfile::default(), limit),
            Err(GameError::InvalidPlyLimit(limit))
        );
    }
    let mut game = Game::new(TerminationProfile::default(), 2).unwrap();
    assert_eq!(game.play(mv("e2e4")).unwrap(), GameOutcome::Ongoing);
    assert_eq!(game.plies(), 1);
    assert_eq!(
        game.play(mv("e7e5")).unwrap(),
        GameOutcome::AdministrativePlyLimit
    );
    assert_eq!(game.plies(), 2);
    let snapshot = game.clone();
    assert_eq!(
        game.play(mv("g1f3")),
        Err(GameError::Terminated(GameOutcome::AdministrativePlyLimit))
    );
    assert_eq!(game, snapshot);
    game.reset();
    assert_eq!(game, Game::new(TerminationProfile::default(), 2).unwrap());
}

#[test]
fn default_limit_accepts_exactly_256_plies() {
    let line = include_str!("../../fixtures/administrative-limit.txt");
    let moves: Vec<_> = line.split_whitespace().map(mv).collect();
    let mut game = Game::default();
    assert_eq!(moves.len(), usize::from(MAX_GAME_PLIES));
    for &played in &moves[..255] {
        assert_eq!(game.play(played).unwrap(), GameOutcome::Ongoing);
    }
    assert_eq!(game.plies(), 255);
    assert_eq!(
        game.play(moves[255]).unwrap(),
        GameOutcome::AdministrativePlyLimit
    );
    assert_eq!(game.plies(), 256);
    assert_eq!(game.history(), moves);
    assert!(game.occurrences.len() <= 257);
    assert_eq!(game.occurrences.values().sum::<u16>(), 257);
    let snapshot = game.clone();
    let legal = game.position().legal_moves().unwrap()[0];
    assert_eq!(
        game.play(legal),
        Err(GameError::Terminated(GameOutcome::AdministrativePlyLimit))
    );
    assert_eq!(game, snapshot);
}

mod reference;
