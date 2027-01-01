"""Independent KFDB v1/v2 reader/writer using python-chess, libsodium and Zstandard."""

import hmac
from pathlib import Path
import struct
import sys

import blake3
from nacl.bindings import (
    crypto_aead_xchacha20poly1305_ietf_decrypt as decrypt,
    crypto_aead_xchacha20poly1305_ietf_encrypt as encrypt,
)
import zstandard as zstd

from reference_archive import MAGIC, FOOTER_MAGIC, inspect, recover_frame

sys.path.insert(0, str(Path(__file__).parents[2] / "knightfall-codec" / "fixtures"))
from reference_codec import encode
from reference_frame import serialize

TEST_KEY = bytes(32)
TEST_ARCHIVE_ID = bytes(range(16))
TARGET = 65536


def keys(key):
    return tuple(blake3.blake3(key, derive_key_context="KnightfallDB v2 " + context).digest()
                 for context in ("chunk AEAD key", "manifest MAC key"))


def signed(header, manifest, footer, mac):
    message = b"KFDB2 manifest" + header + manifest + footer
    h = blake3.blake3(message) if mac is None else blake3.blake3(message, key=mac)
    return h.digest()


def encode_frame(payload):
    return serialize(encode(payload)[0])


def build_v1(payload):
    count = (len(payload) + TARGET - 1) // TARGET
    header = struct.pack("<8sHHHHQII8x", MAGIC, 1, 1, 1, 0, len(payload), TARGET, count)
    frames = bytearray()
    manifest = bytearray()
    for index in range(count):
        offset = index * TARGET
        chunk = payload[offset:offset + TARGET]
        frame = encode_frame(chunk)
        manifest.extend(struct.pack("<QQIIII32s", offset, 40 + len(frames), len(chunk),
                                    len(chunk), len(frame), index, blake3.blake3(chunk).digest()))
        frames.extend(frame)
    footer = struct.pack("<8sQQ", FOOTER_MAGIC, 40 + len(frames), len(manifest))
    return header + frames + manifest + footer + blake3.blake3(header + manifest).digest()


def build(payload, mode, secret):
    count = (len(payload) + TARGET - 1) // TARGET
    chunk_key, mac = keys(secret) if secret is not None else (None, None)
    encrypted = secret is not None
    archive_id = TEST_ARCHIVE_ID if encrypted else bytes(16)
    hint = blake3.blake3(b"KFDB2 key hint" + archive_id, key=mac).digest(length=16) if encrypted else bytes(16)
    flags = int(mode != 0) + 2 * encrypted
    header = struct.pack("<8sHHHHQIIBBB5x16s16s", MAGIC, 2, 1, 1, flags,
                         len(payload), TARGET, count, mode, encrypted, 3 if mode else 0, archive_id, hint)
    blob = bytearray(header)
    manifest = bytearray()
    for index in range(count):
        offset = index * TARGET
        original = payload[offset:offset + TARGET]
        comp = zstd.ZstdCompressor(level=3).compress(original) if mode else original
        applied = mode == 1 or (mode == 2 and len(comp) + 16 <= len(original))
        if not applied:
            comp = original
        encoded_len = len(comp) + 16 * encrypted
        aad = header + struct.pack("<IIIIB", index, len(original), len(comp), encoded_len, applied)
        transformed = encrypt(comp, aad, archive_id + struct.pack("<Q", index), chunk_key) if encrypted else comp
        frame = encode_frame(transformed)
        manifest.extend(struct.pack("<QQIIIIIB3x32s", offset, len(blob), len(original), len(comp),
                                    len(transformed), len(frame), index, applied, blake3.blake3(frame).digest()))
        blob.extend(frame)
    footer = struct.pack("<8sQQ", FOOTER_MAGIC, len(blob), len(manifest))
    return bytes(blob + manifest + footer + signed(header, manifest, footer, mac))


def recover(blob, secret):
    if blob[:10] == MAGIC + b"\x01\x00":
        if secret is not None:
            raise ValueError("encrypted archive required")
        return inspect(blob)[2]
    header = blob[:72]
    magic, rev, codec, revision, flags, total, chunk_size, count, mode, enc, level, aid, hint = struct.unpack(
        "<8sHHHHQIIBBB5x16s16s", header)
    if magic != MAGIC or (rev, codec, revision) != (2, 1, 1) or enc not in (0, 1):
        raise ValueError("unexpected header")
    if enc != (secret is not None):
        raise ValueError("key/profile mismatch")
    if mode not in (0, 1, 2) or flags != int(mode > 0) + 2 * enc or (mode and not 1 <= level <= 9):
        raise ValueError("bad settings")
    chunk_key, mac = keys(secret) if enc else (None, None)
    footer = blob[-56:-32]
    magic, offset, size = struct.unpack("<8sQQ", footer)
    if magic != FOOTER_MAGIC or offset < 72 or offset + size != len(blob) - 56 or size != count * 72:
        raise ValueError("bad manifest location")
    manifest = blob[offset:offset + size]
    if not hmac.compare_digest(signed(header, manifest, footer, mac), blob[-32:]):
        raise ValueError("manifest authentication failed")
    if enc and hint != blake3.blake3(b"KFDB2 key hint" + aid, key=mac).digest(length=16):
        raise ValueError("unexpected key hint")
    output = bytearray()
    pos = 72
    for index in range(count):
        start, location, orig, compressed, transformed, span, ordinal, applied, digest = struct.unpack_from(
            "<QQIIIIIB3x32s", manifest, 72 * index)
        if (start, location, ordinal) != (len(output), pos, index) or orig != min(chunk_size, total - start):
            raise ValueError("bad chunk extent")
        frame = blob[pos:pos + span]
        pos += span
        if pos > offset or blake3.blake3(frame).digest() != digest or transformed != compressed + 16 * enc:
            raise ValueError("bad frame")
        payload = recover_frame(frame, transformed)
        if enc:
            ad = header + struct.pack("<IIIIB", index, orig, compressed, transformed, applied)
            payload = decrypt(payload, ad, aid + struct.pack("<Q", index), chunk_key)
        if applied:
            payload = zstd.ZstdDecompressor().decompress(payload, max_output_size=orig, allow_extra_data=False)
        if len(payload) != orig:
            raise ValueError("bad recovered length")
        output.extend(payload)
    if len(output) != total or pos != offset:
        raise ValueError("bad coverage")
    return bytes(output)


def golden():
    for label, payload, mode, secret in [
        ("v1", b"KnightfallDB v1 fixture", 0, None),
        ("clear", b"\0\xff\xfe", 0, None),
        ("zstd", b"ABCD" * 30, 1, None),
        ("encrypted", b"KnightfallDB v2 fixture", 0, TEST_KEY),
        ("combined", b"ABCD" * 16385, 2, TEST_KEY),
        ("encrypted-empty", b"", 0, TEST_KEY),
    ]:
        frame = build_v1(payload) if label == "v1" else build(payload, mode, secret)
        assert recover(frame, secret) == payload
        if secret is not None:
            try:
                recover(frame, bytes([1]) * 32)
            except ValueError:
                pass
            else:
                raise AssertionError("accepted wrong key")
        # The repeating multi-chunk source is expressed compactly.
        original = "41424344*16385" if label == "combined" else payload.hex()
        print(f"{label}|{original}|{frame.hex()}")


if __name__ == "__main__":
    if sys.argv[1] == "golden":
        golden()
    else:
        source, expected = map(Path, sys.argv[2:4])
        key = Path(sys.argv[4]).read_bytes() if len(sys.argv) == 5 else None
        assert recover(source.read_bytes(), key) == expected.read_bytes()
        print("Independent recovery matched")
