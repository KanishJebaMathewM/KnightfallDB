"""Emit full standard-chess legal move tuples using python-chess."""

from pathlib import Path
import random

import chess

PROMOTIONS = {
    None: 0,
    chess.KNIGHT: 1,
    chess.BISHOP: 2,
    chess.ROOK: 3,
    chess.QUEEN: 4,
}
SEED = 0x4B464442
HISTORIES = 24
MAX_PLIES = 96


def numeric(move):
    return move.from_square, move.to_square, PROMOTIONS[move.promotion]


def emit(case, board, moves, next_move=None):
    encoded = " ".join(",".join(map(str, numeric(move))) for move in moves)
    next_uci = next_move.uci() if next_move else ""
    print(case, board.fen(en_passant="fen"), next_uci, encoded, sep="\t")


def main():
    if chess.__version__ != "1.11.2":
        raise RuntimeError(f"Expected python-chess 1.11.2, got {chess.__version__}")

    fixtures = Path(__file__).with_name("positions.txt")
    for row in fixtures.read_text(encoding="utf-8").splitlines():
        name, fen = row.split("|")
        board = chess.Board(fen)
        if not board.is_valid():
            raise ValueError(f"Invalid chess fixture: {name}")
        emit(name, board, sorted(board.legal_moves, key=numeric))

    rng = random.Random(SEED)
    for game in range(HISTORIES):
        board = chess.Board()
        for ply in range(MAX_PLIES + 1):
            moves = sorted(board.legal_moves, key=numeric)
            if ply == MAX_PLIES or not moves:
                emit(f"game-{game}/{ply}", board, moves)
                break
            next_move = moves[rng.getrandbits(32) % len(moves)]
            emit(f"game-{game}/{ply}", board, moves, next_move)
            board.push(next_move)


if __name__ == "__main__":
    main()
