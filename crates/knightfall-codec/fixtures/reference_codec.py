"""Independent Phase 1C reference (development only, chess 1.11.2)."""

from collections import Counter
from pathlib import Path
import random
import sys
import zlib

import chess

PROFILE = "kf-experimental-termination-v1"
LIMIT = 256
SEED = 0x4B463143
PROMOTIONS = {None: 0, chess.KNIGHT: 1, chess.BISHOP: 2, chess.ROOK: 3, chess.QUEEN: 4}


class Game:
    def __init__(self):
        self.board = chess.Board()
        self.seen = Counter()
        self.record()

    def record(self):
        board = self.board
        key = (board.board_fen(), board.turn, board.castling_xfen(),
               board.ep_square if board.has_legal_en_passant() else None)
        self.seen[key] += 1
        self.occurrences = self.seen[key]

    def choices(self):
        return sorted(self.board.legal_moves,
                      key=lambda m: (m.from_square, m.to_square, PROMOTIONS[m.promotion]))

    def done(self, choices):
        board = self.board
        minors = [p.piece_type for p in board.piece_map().values() if p.piece_type != chess.KING]
        # No optional draw claims, full FIDE deadness search or python-chess
        # insufficient-material shortcut. Both mate and stalemate have no moves.
        return (not choices or minors in ([], [chess.BISHOP], [chess.KNIGHT])
                or self.occurrences >= 5 or board.halfmove_clock >= 150
                or len(board.move_stack) == LIMIT)

    def push(self, move):
        self.board.push(move)
        self.record()


def encode(payload):
    remaining = "".join(f"{byte:08b}" for byte in payload)
    offset = pad = forced = 0
    games = []
    while offset < len(remaining):
        game = Game()
        history = []
        games.append(history)
        while offset < len(remaining):
            choices = game.choices()
            if game.done(choices):
                break
            width = len(choices).bit_length() - 1
            forced += width == 0
            bits = remaining[offset:offset + width]
            offset += len(bits)
            pad = width - len(bits)
            move = choices[int(bits.ljust(width, "0") or "0", 2)]
            history.append(move.uci())
            game.push(move)
    return games, pad, forced


def decode(games, size):
    output = []
    remaining = size * 8
    padding = 0
    for index, history in enumerate(games):
        if not history or not remaining:
            raise ValueError("empty or trailing game")
        game = Game()
        for notation in history:
            choices = game.choices()
            if not remaining or game.done(choices):
                raise ValueError("move after payload or game ended")
            rank = choices.index(chess.Move.from_uci(notation))
            width = len(choices).bit_length() - 1
            if rank >= 1 << width:
                raise ValueError("rank outside payload range")
            actual = min(remaining, width)
            bits = f"{rank:0{width}b}" if width else ""
            padding = width - actual
            if "1" in bits[actual:]:
                raise ValueError("nonzero padding")
            output.append(bits[:actual])
            remaining -= actual
            game.push(choices[rank])
        if remaining and index + 1 < len(games) and not game.done(game.choices()):
            raise ValueError("premature reset")
    if remaining:
        raise ValueError("truncated payload")
    bits = "".join(output)
    return bytes(int(bits[i:i + 8], 2) for i in range(0, len(bits), 8)), padding


def demo_cases():
    return (b"", b"\0", b"\xff", b"Hello KnightfallDB!", b"\x00\xff\xfe\x80\x01",
            b"\0" * 40)


def corpus():
    rng = random.Random(SEED)
    yield from demo_cases()
    yield from (bytes([byte]) for byte in range(256))
    yield from (bytes(range(256)), "Café ♞".encode(), b"\0\xff" * 100,
                zlib.compress(b"Phase 1C!" * 64), rng.randbytes(1024))
    yield from (rng.randbytes(size) for size in range(2, 66))


def record(payload):
    games, pad, forced = encode(payload)
    decoded, decoded_pad = decode(games, len(payload))
    assert (decoded, decoded_pad) == (payload, pad)
    moves = "/".join(" ".join(history) for history in games)
    return f"{payload.hex()}|1|1|{PROFILE}|{len(payload) * 8}|{pad}|{forced}|{decoded.hex()}|{moves}"


def main():
    assert chess.__version__ == "1.11.2"
    mode = sys.argv[1]
    if mode == "emit":
        for payload in corpus():
            print(record(payload))
    elif mode == "golden":
        path = Path(__file__).with_name("draft-codec-v1.txt")
        content = "# payload_hex|codec|revision|profile|bits|padding_bits|forced_plies|recovered_hex|games\n"
        path.write_bytes((content + "\n".join(map(record, demo_cases())) + "\n").encode("ascii"))
    elif mode == "verify":
        checked = 0
        for line in sys.stdin:
            payload_hex, moves = line.rstrip("\r\n").split("|")
            payload = bytes.fromhex(payload_hex)
            games = [history.split() for history in moves.split("/")] if moves else []
            decoded, padding = decode(games, len(payload))
            expected, expected_padding, _ = encode(payload)
            assert (decoded, padding, games) == (payload, expected_padding, expected)
            checked += 1
        print(checked)
    else:
        raise ValueError(mode)


if __name__ == "__main__":
    main()
