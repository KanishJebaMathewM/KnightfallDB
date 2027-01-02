# Persistent storage benchmarks

Run the release example with a local, access-restricted temporary directory on the filesystem being measured.

```sh
cargo run --release --locked -p knightfall-catalog --example storage_bench
cargo run --release --locked -p knightfall-catalog --example storage_bench -- --full 3
cargo build --release --locked -p knightfall-cli
python benchmarks/storage/acceptance.py target/release/knightfall
```

The quick mode measures 96 B, 1 KiB, 64 KiB, and 256 KiB. The full mode adds 1 MiB and 10 MiB. The optional repeat count publishes successive versions of each resource. Each profile runs against deterministic compressible records and xorshift-generated high-entropy bytes. All reads compare original and recovered bytes. CSV reports wall-clock latency, verified persistence, redb write transactions, snapshot lookup, original and retained frame bytes and the redb file length, and checkpoint intervals for staging writes, file sync and immutable publication. The harness also runs one- and four-writer transaction workloads. The application-level timings include production sync calls. Encode includes archive transforms and sequential scratch writes. Persist includes verification reads and manifest/receipt materialization. Lookup includes manifest parsing. Frame and catalog byte lengths are logical file lengths.

The process acceptance script uses separate CLI processes, generated local keys, a synthetic 10 MiB compressible payload and a deterministic 256 KiB high-entropy replacement. It verifies current and previous outputs using SHA-256. The catalog integration suite injects commit failure and checks visibility through a reopen. [Stored publication tests](../../crates/knightfall-catalog/tests/publication.rs)

For detailed compression, encryption and chess transform costs, run the existing [archive stage benchmark](../codec/archive-profiles.md). The storage harness reports actual engine timings and file lengths. Physical allocation and power-cut recovery require separate collection. [Windows release results](phase-2c.md)
