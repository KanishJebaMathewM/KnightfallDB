"""Independent little-endian frame reference, backed by python-chess 1.11.2."""

from pathlib import Path
import os
import random
import struct
import sys

import chess

from reference_codec import LIMIT, PROFILE, PROMOTIONS, corpus, decode, demo_cases, encode

PIECES = {code: piece for piece, code in PROMOTIONS.items()}


def serialize(games):
    frame = bytearray(struct.pack("<I", len(games)))
    for game in games:
        if not 1 <= len(game) <= LIMIT:
            raise ValueError("invalid ply count")
        frame.extend(struct.pack("<H", len(game)))
        for uci in game:
            move = chess.Move.from_uci(uci)
            fields = move.from_square, move.to_square, PROMOTIONS[move.promotion]
            frame.extend(struct.pack("<H", fields[0] + fields[1] * 64 + fields[2] * 4096))
    return bytes(frame)


def parse(frame):
    if len(frame) < 4:
        raise ValueError("truncated header")
    count, = struct.unpack_from("<I", frame)
    offset = 4
    if count > (len(frame) - offset) // 4:
        raise ValueError("impossible game count")
    games = []
    for _ in range(count):
        if offset + 2 > len(frame):
            raise ValueError("truncated ply count")
        plies, = struct.unpack_from("<H", frame, offset)
        offset += 2
        if not 1 <= plies <= LIMIT or offset + 2 * plies > len(frame):
            raise ValueError("invalid or truncated game")
        game = []
        for _ in range(plies):
            word, = struct.unpack_from("<H", frame, offset)
            offset += 2
            from_square = word % 64
            to_square = (word // 64) % 64
            promotion = word // 4096
            if promotion not in PIECES:
                raise ValueError("reserved bit or invalid promotion")
            game.append(chess.Move(from_square, to_square, PIECES[promotion]).uci())
        games.append(game)
    if offset != len(frame):
        raise ValueError("trailing frame bytes")
    return games


def contents(payload, frame):
    games = parse(frame)
    recovered, _ = decode(games, len(payload))
    assert recovered == payload
    assert serialize(games) == frame
    return games


def make_record(payload):
    games, padding, forced = encode(payload)
    frame = serialize(games)
    assert contents(payload, frame) == games
    moves = "/".join(" ".join(game) for game in games)
    return f"{payload.hex()}|1|1|{PROFILE}|{len(payload) * 8}|{padding}|{forced}|{payload.hex()}|{moves}|{frame.hex()}"


def malformed():
    hello = b"Hello KnightfallDB!"
    games, _, _ = encode(hello)
    frame = serialize(games)
    padded = b"\x00\xff\xfe\x80\x01"
    pad_frame = bytearray(serialize(encode(padded)[0]))
    last_game = parse(pad_frame)[-1]
    # For this fixed fixture the final rank has two low padding bits.
    from reference_codec import Game
    board = Game()
    for word in last_game[:-1]:
        board.push(chess.Move.from_uci(word))
    choices = board.choices()
    last_game[-1] = choices[choices.index(chess.Move.from_uci(last_game[-1])) | 1].uci()
    yield "padding", len(padded), serialize([last_game])
    yield "empty", 0, b""
    for size in range(1, 4):
        yield f"short-header-{size}", len(hello), frame[:size]
    yield "count", len(hello), b"\xff\xff\xff\xff"
    yield "truncated", len(hello), frame[:-1]
    yield "trailing", len(hello), frame + b"\0"
    yield "zero-plies", len(hello), frame[:4] + b"\0\0" + frame[6:]
    yield "excess-plies", len(hello), frame[:4] + b"\x01\x01" + frame[6:]
    yield "reserved", len(hello), frame[:7] + bytes([frame[7] | 128]) + frame[8:]
    yield "promotion", len(hello), frame[:7] + bytes([frame[7] | 112]) + frame[8:]
    yield "illegal", len(hello), frame[:6] + b"\x00\x00" + frame[8:]
    yield "reset", len(hello), serialize([games[0][:1], games[0][1:]])
    yield "wrong-length", 1, frame
    yield "missing", len(hello), b"\0" * 4
    yield "empty-with-games", 0, frame


def malformed_records():
    for name, size, frame in malformed():
        try:
            decode(parse(frame), size)
        except ValueError:
            yield f"{name}|{size}|{frame.hex()}"
        else:
            raise AssertionError(f"unexpectedly accepted {name}")




def hardening_fixtures():
    rng = random.Random(0x4B463145)
    wanted = {3: "promotion", 8: "en-passant", 11: "castling"}
    for index in range(12):
        payload = rng.randbytes(80)
        if index not in wanted:
            continue
        events = set()
        for game in encode(payload)[0]:
            board = chess.Board()
            for uci in game:
                move = chess.Move.from_uci(uci)
                if move.promotion is not None:
                    events.add("promotion")
                if board.is_en_passant(move):
                    events.add("en-passant")
                if board.is_castling(move):
                    events.add("castling")
                board.push(move)
        assert wanted[index] in events
        yield f"{wanted[index]}|{make_record(payload)}"

def extended():
    rng = random.Random(0x4B463145)
    cases = int(os.environ.get("KNIGHTFALL_REFERENCE_CASES", "2048"))
    for index in range(cases):
        size = 2 + rng.randrange(23)
        if index % 4 == 0:
            yield bytes([rng.randrange(256)]) * size
        else:
            yield rng.randbytes(size)
    yield rng.randbytes(2048)
    yield rng.randbytes(4096)

def main():
    assert chess.__version__ == "1.11.2"
    mode = sys.argv[1]
    if mode == "emit":
        for payload in corpus():
            print(make_record(payload))
    elif mode == "emit-extended":
        for payload in extended():
            print(make_record(payload))
    elif mode == "hardening":
        for line in hardening_fixtures():
            print(line)
    elif mode == "golden":
        folder = Path(__file__).parent
        valid_header = "# payload_hex|codec|revision|profile|bits|padding_bits|forced_plies|recovered_hex|games|frame_hex\n"
        bad_header = "# case|expected_payload_length|frame_hex\n"
        (folder / "draft-frames-v1.txt").write_bytes(
            (valid_header + "\n".join(map(make_record, demo_cases())) + "\n").encode("ascii"))
        (folder / "malformed-frames-v1.txt").write_bytes(
            (bad_header + "\n".join(malformed_records()) + "\n").encode("ascii"))
    elif mode == "verify":
        checked = 0
        for line in sys.stdin:
            payload_hex, frame_hex = line.strip().split("|")
            payload, frame = bytes.fromhex(payload_hex), bytes.fromhex(frame_hex)
            games = contents(payload, frame)
            assert games == encode(payload)[0]
            checked += 1
        print(checked)
    elif mode == "malformed":
        for line in malformed_records():
            print(line)
    else:
        raise ValueError(mode)


if __name__ == "__main__":
    main()
