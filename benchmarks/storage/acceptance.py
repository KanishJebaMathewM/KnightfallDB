"""Run process-separated Phase 2C acceptance with disposable synthetic inputs."""
import argparse
import hashlib
from pathlib import Path
import random
import subprocess
import tempfile
import time


def digest(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)

    with tempfile.TemporaryDirectory(prefix="knightfall-acceptance-") as directory:
        work = Path(directory).resolve()

        def launch(*command, success=True):
            start = time.perf_counter()
            result = subprocess.run([binary, *command], cwd=work, capture_output=True, text=True)
            elapsed = time.perf_counter() - start
            print(f"knightfall {' '.join(command)} [{elapsed:.3f} s, exit {result.returncode}]")
            print((result.stdout or result.stderr).strip())
            assert (result.returncode == 0) == success, result

        def same(before, after):
            expected = digest(work / before)
            actual = digest(work / after)
            assert actual == expected
            print(f"{after}: {(work / after).stat().st_size} bytes, SHA-256 {actual}")

        (work / "original.bin").write_bytes(bytes(10 * 1024 * 1024))
        generator = random.Random(8468)
        (work / "updated.bin").write_bytes(generator.randbytes(256 * 1024))
        launch("store", "init", "root")
        launch("archive", "keygen", "local.key")
        options = ("--compression", "zstd", "--encrypt", "--key-file", "local.key")
        first = ("store", "put", "root", "demo/file", "original.bin", *options,
                 "--idempotency", "00000000000000000000000000000001")
        launch(*first)
        launch("store", "verify", "root", "demo/file", "--key-file", "local.key")
        launch("store", "get", "root", "demo/file", "recovered.bin", "--key-file", "local.key")
        same("original.bin", "recovered.bin")
        launch("store", "put", "root", "demo/file", "updated.bin", *options, "--expected", "1")
        launch("store", "get", "root", "demo/file", "latest.bin", "--key-file", "local.key")
        same("updated.bin", "latest.bin")
        launch("store", "get", "root", "demo/file", "historical.bin", "--version", "1", "--key-file", "local.key")
        same("original.bin", "historical.bin")
        launch(*first)
        launch("store", "versions", "root", "demo/file")
        launch("store", "put", "root", "demo/file", "updated.bin", *options, "--expected", "1", success=False)
        launch("store", "verify", "root", "demo/file", "--key-file", "local.key")


if __name__ == "__main__":
    main()
