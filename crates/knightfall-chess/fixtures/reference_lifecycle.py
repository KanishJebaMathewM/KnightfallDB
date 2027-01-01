"""Emit lifecycle observations using python-chess public APIs."""

from collections import Counter
from pathlib import Path
import random

import chess

from reference_moves import numeric

LIMIT = 256
SEED = 0x4B463142
RANDOM_HISTORIES = 64

CURATED = [
    ("white-bishop", "4k3/8/8/8/8/2B5/8/4K3 w - - 0 1", ()),
    ("black-knight", "4k3/8/2n5/8/8/8/8/4K3 b - - 0 1", ()),
    ("two-knights-mate", "k7/2K5/2N5/3N4/8/8/8/8 w - - 0 1", ("d5b6",)),
    ("same-color-bishops", "4k3/8/2b5/8/8/8/6B1/4K3 w - - 0 1", ()),
    ("locked-pawns", "4k3/8/p1p1p1p1/PpPpPpPp/1P1P1P1P/8/8/4K3 w - - 0 1", ()),
    ("no-en-passant-capturer", "4k3/8/8/3p4/8/8/8/4K3 w - d6 0 2", ()),
    ("horizontal-en-passant-pin", "4k3/8/8/r4pPK/8/8/8/8 w - f6 0 2", ()),
    ("black-en-passant", "4k3/8/8/8/3Pp3/8/8/4K3 b - d3 0 1", ("e4d3",)),
    ("quiet-clock-boundaries", chess.STARTING_FEN.replace("0 1", "98 50"),
     ("g1f3", "g8f6", "f3g1")),
    ("automatic-75", chess.STARTING_FEN.replace("0 1", "148 80"), ("g1f3", "g8f6")),
    ("fivefold-on-150", chess.STARTING_FEN.replace("0 1", "134 80"),
     ("g1f3", "g8f6", "f3g1", "f6g8") * 4),
    ("mate-on-150", "7k/5Q2/6K1/8/8/8/8/8 w - - 149 80", ("f7g7",)),
    ("stalemate-on-150", "7k/4Q3/6K1/8/8/8/8/8 w - - 149 80", ("e7f7",)),
    ("capture-to-dead", "4k3/8/8/8/8/8/4r3/4K3 w - - 31 80", ("e1e2",)),
]

SCRIPTED = {
    "fivefold": ("g1f3", "g8f6", "f3g1", "f6g8") * 4,
    "fools-mate": ("f2f3", "e7e5", "g2g4", "d8h4"),
    "short-admin": ("e2e4", "e7e5"),
}


def verify_elementary_mate_impossibility():
    # Check every placement in which the minor could give check. The bare
    # king cannot give legal check. Color symmetry covers a black minor.
    checked = Counter()
    for piece, attacks in ((chess.BISHOP, chess.BB_DIAG_ATTACKS),
                           (chess.KNIGHT, chess.BB_KNIGHT_ATTACKS)):
        for minor in chess.SQUARES:
            targets = attacks[minor][0] if piece == chess.BISHOP else attacks[minor]
            for defender in chess.scan_forward(targets):
                for attacker in chess.SQUARES:
                    if (attacker in (minor, defender)
                            or chess.square_distance(attacker, defender) <= 1):
                        continue
                    board = chess.Board.empty()
                    board.turn = chess.BLACK
                    board.set_piece_at(attacker, chess.Piece(chess.KING, chess.WHITE))
                    board.set_piece_at(defender, chess.Piece(chess.KING, chess.BLACK))
                    board.set_piece_at(minor, chess.Piece(piece, chess.WHITE))
                    if board.is_valid() and board.is_check():
                        assert not board.is_checkmate(), board.fen()
                        checked[piece] += 1
    print("proof", checked[chess.BISHOP], checked[chess.KNIGHT], sep="\t")


def emit_history(case, board, limit, moves, rng=None):
    if not board.is_valid():
        raise ValueError(f"Invalid lifecycle fixture {case}: {board.fen()}")

    occurrences = Counter()
    for ply in range(limit + 1):
        legal_ep = board.ep_square if board.has_legal_en_passant() else None
        rights = board.castling_xfen()
        repetition_key = (board.board_fen(), board.turn, rights, legal_ep)
        occurrences[repetition_key] += 1
        count = occurrences[repetition_key]
        fivefold = board.is_fivefold_repetition()
        assert fivefold == (count >= 5), (case, ply)
        material = list(board.piece_map().values())
        non_kings = [piece.piece_type for piece in material if piece.piece_type != chess.KING]
        elementary_dead = non_kings in ([], [chess.BISHOP], [chess.KNIGHT])
        if elementary_dead:
            assert board.is_insufficient_material()
        reason = next(name for applies, name in (
            (board.is_checkmate(), "Checkmate"),
            (board.is_stalemate(), "Stalemate"),
            (elementary_dead, "ProvenDeadPosition"),
            (fivefold, "FivefoldRepetition"),
            (board.is_seventyfive_moves(), "SeventyFiveMoveDraw"),
            (ply == limit, "AdministrativePlyLimit"),
            (True, "Ongoing"),
        ) if applies)

        move = None
        if reason == "Ongoing":
            if rng is not None:
                choices = sorted(board.legal_moves, key=numeric)
                if int(case.split("-")[-1]) % 2 == 0:
                    captures = [candidate for candidate in choices if board.is_capture(candidate)]
                    if captures and rng.getrandbits(1):
                        choices = captures
                move = choices[rng.getrandbits(32) % len(choices)]
            elif ply < len(moves):
                move = board.parse_uci(moves[ply])
        masks = [int(board.pieces_mask(piece, chess.WHITE) | board.pieces_mask(piece, chess.BLACK))
                 for piece in chess.PIECE_TYPES]
        masks.append(board.occupied_co[chess.WHITE])
        print(case, ply, limit, board.fen(en_passant="fen"), ",".join(map(str, masks)),
              rights, "-" if legal_ep is None else legal_ep, count, reason,
              move.uci() if move else "", sep="\t")
        if move is None:
            if rng is None:
                assert ply == len(moves), (case, ply, moves)
            return
        board.push(move)


def main():
    if chess.__version__ != "1.11.2":
        raise RuntimeError(f"Expected python-chess 1.11.2, got {chess.__version__}")
    verify_elementary_mate_impossibility()
    fixtures = Path(__file__).with_name("positions.txt")
    for row in fixtures.read_text(encoding="utf-8").splitlines():
        name, fen = row.split("|")
        emit_history(f"fixture-{name}", chess.Board(fen), LIMIT, ())
    for name, fen, moves in CURATED:
        emit_history(f"edge-{name}", chess.Board(fen), LIMIT, moves)
    for name, moves in SCRIPTED.items():
        emit_history(f"game-{name}", chess.Board(), len(moves) if name == "short-admin" else LIMIT, moves)
    for game in range(RANDOM_HISTORIES):
        emit_history(f"game-random-{game}", chess.Board(), LIMIT, (), random.Random(SEED + game))


if __name__ == "__main__":
    main()
