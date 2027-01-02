"""Build disposable libFuzzer corpora from the committed independent fixtures."""

from pathlib import Path

root = Path(__file__).resolve().parent
fixtures = root.parent / "crates" / "knightfall-codec" / "fixtures"


def save(target, name, data):
    directory = root / "corpus" / target
    directory.mkdir(parents=True, exist_ok=True)
    (directory / name).write_bytes(data)


def rows(path):
    return (line.split("|") for line in path.read_text().splitlines() if not line.startswith("#"))


golden = list(rows(fixtures / "draft-frames-v1.txt"))
golden += [row[1:] for row in rows(fixtures / "hardening-frames-v1.txt")]
for i, row in enumerate(golden):
    payload = bytes.fromhex(row[0])
    frame = bytes.fromhex(row[-1])
    save("payload", f"payload-{i}", payload)
    save("mutation", f"valid-{i}", b"\0\0" + payload)
    save("frame", f"valid-{i}", bytes([len(payload)]) + frame)
    if len(frame) >= 6:
        plies = int.from_bytes(frame[4:6], "little")
        save("replay", f"valid-{i}", bytes([len(payload)]) + frame[6:6 + 2 * plies])
    save("limits", f"valid-{i}", bytes([255, 255, 255, len(payload)]) + frame)
    save("context", f"valid-{i}", bytes([len(payload), 1, 1, 1]) + frame)
    save("boundary", f"valid-{i}", bytes([2, 2]) + payload)
    for j in range(4, min(len(frame), 16), 2):
        save("word", f"valid-{i}-{j}", frame[j:j + 2])

for label, size, frame in rows(fixtures / "malformed-frames-v1.txt"):
    for target in ("frame", "replay"):
        save(target, label, bytes([int(size)]) + bytes.fromhex(frame))

for word in (0, 0x4000, 0x5000, 0x7000, 0x8000, 0xffff):
    save("word", f"word-{word:04x}", word.to_bytes(2, "little"))

archive_fixtures = root.parent / "crates" / "knightfall-format" / "fixtures"
for label, _, frame in rows(archive_fixtures / "golden-archives.txt"):
    save("archive_header", label, bytes.fromhex(frame))
save("archive_transform", "truncated-zstd", bytes.fromhex("020328b52ffd"))
save("archive_transform", "invalid-level", bytes.fromhex("01ff28b52ffd00"))

# Preserve exact headers and manifest/footer bytes from the independent archives.
archive_fixtures = root.parent / "crates" / "knightfall-format" / "fixtures"
for index, row in enumerate(rows(archive_fixtures / "golden-archives.txt")):
    for field in row:
        if not field.startswith("4b4644420d0a1a0a"):
            continue
        archive = bytes.fromhex(field)
        revision = int.from_bytes(archive[8:10], "little")
        offset = int.from_bytes(archive[-48:-40], "little")
        header = 40 if revision == 1 else 72
        save("detached_manifest", f"archive-{index}", bytes([revision - 1]) + archive[:header] + archive[offset:])
