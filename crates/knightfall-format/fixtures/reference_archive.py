"""Independent Python reader and writer for revision 1 .kfdb archives."""

import struct
import sys
from pathlib import Path

import blake3
import chess

MAGIC = b"KFDB\x0d\x0a\x1a\x0a"
FOOTER_MAGIC = b"KFDBEND!"
CHUNK_MIN = 64 * 1024
CHUNK_MAX_IMPLEMENTED = 1024 * 1024

def read_header(blob):
    if len(blob) < 40:
        raise ValueError("truncated header")
    if blob[:8] != MAGIC:
        raise ValueError("invalid magic")
    revision, codec, codec_revision, flags = struct.unpack_from("<HHHH", blob, 8)
    payload_len, = struct.unpack_from("<Q", blob, 16)
    chunk_len, chunk_count = struct.unpack_from("<II", blob, 24)
    reserved = blob[32:40]
    if revision != 1:
        raise ValueError("unsupported container revision")
    if codec != 1 or codec_revision != 1:
        raise ValueError("unsupported codec")
    if flags != 0:
        raise ValueError("unsupported flags")
    if reserved != bytes(8):
        raise ValueError("nonzero reserved bytes")
    if not (CHUNK_MIN <= chunk_len <= CHUNK_MAX_IMPLEMENTED) or chunk_len & (chunk_len - 1):
        raise ValueError("unsupported chunk size")
    expected = 0 if payload_len == 0 else (payload_len + chunk_len - 1) // chunk_len
    if chunk_count != expected:
        raise ValueError("invalid chunk count")
    return payload_len, chunk_len, chunk_count

def parse_frame(frame, payload_len):
    if len(frame) < 4:
        raise ValueError("truncated frame")
    count, = struct.unpack_from("<I", frame, 0)
    if count > (len(frame) - 4) // 4:
        raise ValueError("impossible frame game count")
    offset = 4
    promotions = {0: None, 1: chess.KNIGHT, 2: chess.BISHOP, 3: chess.ROOK, 4: chess.QUEEN}
    games = []
    for _ in range(count):
        if offset + 2 > len(frame):
            raise ValueError("truncated frame")
        plies, = struct.unpack_from("<H", frame, offset)
        offset += 2
        if not 1 <= plies <= 256 or offset + 2 * plies > len(frame):
            raise ValueError("invalid frame game")
        game = []
        for _ in range(plies):
            word, = struct.unpack_from("<H", frame, offset)
            offset += 2
            if word & 0x8000:
                raise ValueError("reserved frame bit")
            promotion = word >> 12
            if promotion not in promotions:
                raise ValueError("invalid promotion")
            from_square = word & 63
            to_square = (word >> 6) & 63
            move = chess.Move(from_square, to_square, promotions[promotion])
            game.append(move.uci())
        games.append(game)
    if offset != len(frame):
        raise ValueError("trailing frame bytes")
    if payload_len == 0 and count != 0:
        raise ValueError("empty payload has games")
    return games

def recover_frame(frame, payload_len):
    sys.path.insert(0, str(Path(__file__).parents[2] / "knightfall-codec" / "fixtures"))
    from reference_codec import Game

    games = parse_frame(frame, payload_len)
    output = []
    remaining = payload_len * 8
    for history_index, history in enumerate(games):
        if not history:
            raise ValueError("empty game")
        game = Game()
        for uci in history:
            choices = game.choices()
            if not remaining or game.done(choices):
                raise ValueError("move after payload or game ended")
            move = chess.Move.from_uci(uci)
            rank = choices.index(move)
            width = len(choices).bit_length() - 1
            if rank >= 1 << width:
                raise ValueError("rank outside payload range")
            actual = min(remaining, width)
            bits = f"{rank:0{width}b}" if width else ""
            if "1" in bits[actual:]:
                raise ValueError("nonzero padding")
            output.append(bits[:actual])
            remaining -= actual
            game.push(move)
        if remaining and history_index + 1 < len(games) and not game.done(game.choices()):
            raise ValueError("unexpected game reset")
    if remaining:
        raise ValueError("truncated payload")
    bits = "".join(output)
    return bytes(int(bits[index:index + 8], 2) for index in range(0, len(bits), 8))

def inspect(blob):
    payload_len, chunk_len, chunk_count = read_header(blob)
    if len(blob) < 96:
        raise ValueError("truncated footer")
    footer_offset = len(blob) - 56
    footer = blob[footer_offset:]
    if footer[:8] != FOOTER_MAGIC:
        raise ValueError("invalid footer magic")
    manifest_offset, manifest_len = struct.unpack_from("<QQ", footer, 8)
    if manifest_len != chunk_count * 64:
        raise ValueError("invalid manifest length")
    if manifest_offset < 40 or manifest_offset + manifest_len != footer_offset:
        raise ValueError("invalid manifest offset")
    manifest = blob[manifest_offset:manifest_offset + manifest_len]
    digest = struct.unpack_from("<32s", footer, 24)[0]
    if blake3.blake3(blob[:40] + manifest).digest() != digest:
        raise ValueError("manifest digest mismatch")

    payload_offset = 0
    block_offset = 40
    chunks = []
    for ordinal in range(chunk_count):
        entry = manifest[ordinal * 64:(ordinal + 1) * 64]
        original_offset, encoded_offset, original_len, transformed_len, encoded_len, stored_ordinal, original_digest = struct.unpack("<QQIIII32s", entry)
        if original_offset != payload_offset or encoded_offset != block_offset:
            raise ValueError("invalid manifest offset")
        if transformed_len != original_len or stored_ordinal != ordinal:
            raise ValueError("invalid manifest entry")
        is_final = ordinal + 1 == chunk_count
        if original_len > chunk_len or (is_final and original_len != payload_len - payload_offset):
            raise ValueError("invalid chunk length")
        if not is_final and original_len != chunk_len:
            raise ValueError("invalid nonfinal chunk")
        frame = blob[block_offset:block_offset + encoded_len]
        if len(frame) != encoded_len or block_offset + encoded_len > manifest_offset:
            raise ValueError("invalid encoded block")
        recovered = recover_frame(frame, original_len)
        if blake3.blake3(recovered).digest() != original_digest:
            raise ValueError("chunk digest mismatch")
        chunks.append(recovered)
        payload_offset += original_len
        block_offset += encoded_len
    if block_offset != manifest_offset or payload_offset != payload_len:
        raise ValueError("archive coverage mismatch")
    return payload_len, chunk_count, b"".join(chunks)

def main():
    if len(sys.argv) != 3:
        raise SystemExit("usage: reference_archive.py inspect ARCHIVE | verify ARCHIVE")
    mode, archive = sys.argv[1:]
    if mode not in ("inspect", "verify"):
        raise SystemExit("unsupported mode")
    payload_len, chunk_count, payload = inspect(Path(archive).read_bytes())
    print(payload_len, chunk_count)

if __name__ == "__main__":
    main()
