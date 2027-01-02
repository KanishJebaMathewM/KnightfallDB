# KnightfallDB command line

The CLI can write and recover a bounded draft game block. It uses codec ID 1, revision 1 and the fixed experimental termination profile. Supply the original byte length explicitly when reading a frame. The encode command reports that length.

```sh
cargo build --release --locked -p knightfall-cli
knightfall encode-block input.bin --output encoded.kfblock
knightfall inspect-block encoded.kfblock --expected-bytes 19
knightfall decode-block encoded.kfblock --expected-bytes 19 --output recovered.bin
cmp input.bin recovered.bin
```

Run these commands with the built binary on PATH, or use `cargo run --release --locked -p knightfall-cli -- <command>`. Set `19` to the exact size printed by the encoder. On PowerShell, compare `(Get-FileHash input.bin).Hash -eq (Get-FileHash recovered.bin).Hash` or use a byte comparison.

Both writers require new output paths and reject existing files, including an input file reused as an output. The codec validates before the CLI creates the destination. A failed I/O write can leave a partial new file. The CLI bounds file reads at the codec input and frame size limits.

Inspection reports payload and frame sizes, game and ply counts, and storage amplification. For payloads up to 64 bytes it also prints the moves in canonical coordinate notation. See the [frame specification](../../docs/specifications/game-framing.md) and [resource limits](../knightfall-codec/README.md). The `.kfblock` extension is a draft development convention.

## `.kfdb` archives

The archive command is a local, bounded implementation of revision 1. It writes no plaintext
copy alongside the chess-encoded blocks.

```sh
knightfall archive encode input.bin output.kfdb --chunk-size 262144
knightfall archive inspect output.kfdb
knightfall archive verify output.kfdb
knightfall archive decode output.kfdb recovered.bin
cmp input.bin recovered.bin
```

The default chunk size is 256 KiB. Supported implementation chunk sizes are powers of two from
64 KiB through 1 MiB. Archive inspection reports structural metadata; use `verify` for semantic
replay and chunk digest verification. Every writer and reader rejects an existing output path,
and extraction publishes only after all chunks decode successfully.

The profile is uncompressed and unencrypted. BLAKE3 digests detect accidental damage but do not
authenticate an archive changed by an attacker. See the [container specification](../../docs/specifications/container.md).

## Compressed and encrypted archives

```sh
knightfall archive encode input.bin raw.kfdb
knightfall archive encode input.bin compressed.kfdb --compression zstd --compression-level 3
knightfall archive keygen archive.key
knightfall archive encode input.bin encrypted.kfdb --encrypt --key-file archive.key
knightfall archive encode input.bin combined.kfdb --compression auto --encrypt --key-file archive.key
knightfall archive inspect combined.kfdb
knightfall archive inspect combined.kfdb --key-file archive.key
knightfall archive verify combined.kfdb --key-file archive.key
knightfall archive decode combined.kfdb recovered.bin --key-file archive.key
cmp input.bin recovered.bin
```

Unmodified raw encode still writes revision 1. New profiles write [revision 2](../../docs/specifications/container-v2.md). Inspection without a key reports structural metadata. Keyed inspection authenticates the manifest, and verify replays and checks every chunk. On PowerShell, compare file hashes with `Get-FileHash`.

Generate keys inside a directory restricted to your local account. Back up key files securely and separately from archives. Losing the key prevents recovery. The key file is exactly 32 bytes and never belongs in Git or a command-line secret value. Unix temporary outputs are created with permission 0600. On Windows, the process inherits the directory ACL. Encrypted recovery publishes to a new path only after complete verification. Filesystems must support local hard-link publication. Use smaller target chunks if compression or a tag would exceed the 1 MiB transformed limit.

## Local transactional storage

```sh
knightfall store init ./data
knightfall archive keygen team.key
knightfall store put ./data docs/report input.bin --compression zstd --encrypt --key-file team.key --idempotency 11111111111111111111111111111111
knightfall store put ./data docs/report revision.bin --expected 1
knightfall store list ./data
knightfall store versions ./data docs/report
knightfall store inspect ./data docs/report --version 1
knightfall store verify ./data docs/report --version 1 --key-file team.key
knightfall store get ./data docs/report recovered.bin --version 1 --key-file team.key
knightfall store export ./data docs/report portable.kfdb --version 1
knightfall store operation ./data 11111111111111111111111111111111
knightfall store reconcile ./data
```

`put` defaults to creating a resource with expected head zero. Use the same explicit 32-digit lowercase hexadecimal idempotency ID and original arguments to retry after interruption. Use `--expected N` to replace an existing head, and `--version N` to select history. A raw archive uses revision 1 by default. `--revision 2` also permits a raw draft revision-2 archive. Compression, encryption, and key handling follow the archive command. Extract and export to a fresh path outside the root. List commands accept bounded pagination with `--after` and `--limit`. `store cancel ROOT ID` invalidates a pending generation. Exit status 0 means success and a storage operation error exits with status 1. [Durability and data-root requirements](../../docs/specifications/storage.md)
