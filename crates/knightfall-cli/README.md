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

Inspection reports payload and frame sizes, game and ply counts, and storage amplification. For payloads up to 64 bytes it also prints the moves in canonical coordinate notation. See the [frame specification](../../docs/specifications/game-framing.md) and [resource limits](../knightfall-codec/README.md). The `.kfblock` extension is a draft development convention. The `.kfdb` archive remains a [separate specification](../../docs/specifications/container.md).
