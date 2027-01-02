# Phase 2C status

The local storage draft persists immutable chess frames through the filesystem provider and publishes their ordered references through redb 2.6.4. Current and historical snapshots recover through the existing revision-1 and revision-2 readers. The CLI adds compare-and-set puts, persistent idempotency, verification, no-clobber extraction, portable export, and observational reconciliation.

- [Storage schema, receipts and durability](docs/specifications/storage.md)
- [CLI local storage workflow](crates/knightfall-cli/README.md#local-transactional-storage)
- [Measured Windows acceptance and storage benchmarks](benchmarks/storage/phase-2c.md)

Phase 2B entered main through PR #8. Its hosted jobs passed on Linux, macOS and Windows. The current main baseline passed the existing Windows GNU tests, while warning-denied Clippy failed after the RustCrypto dependency update. The storage branch restores the Phase 2B cipher dependency and preserves both archive wire revisions. RustSec flagged the ctutils version picked by Rust 1.85 for the newer cipher dependency. The first fixed ctutils release requires Rust 1.87. [RustSec advisory](https://rustsec.org/advisories/RUSTSEC-2026-0385.html) [Phase 2B workspace](https://github.com/KanishJebaMathewM/KnightfallDB/actions/runs/53177534912) | [Main baseline CI](https://github.com/KanishJebaMathewM/KnightfallDB/actions/runs/53269539109)

Failure-injection tests exercise staging, partial writes, sync, immutable link, receipt checks, transactional metadata updates, commit and lost acknowledgement. The observed invariant is that a failure before commit leaves the previous head visible, while a failure after commit is resolved by idempotent retry. Concurrent tests cover expected-head conflicts, retained snapshots, independent resources, cancellation and competing generations. The filesystem receipt describes the selected synchronization level. Physical power-loss verification and safe reachability-based reclamation remain Phase 2D work after review and merge.

# Phase 2B status

Draft revision 2 adds optional bounded Zstandard compression and XChaCha20-Poly1305 encryption with a separately keyed manifest authenticator. Revision 1 remains available unchanged. New archive payloads continue to be represented entirely by legal chess moves. The CLI adds profile selection, keyed verification and extraction, and local key generation.

- [Revision 2 wire and authentication contract](docs/specifications/container-v2.md)
- [Implementation decision](docs/adr/0019-secure-archive-profiles.md)
- [CLI usage](crates/knightfall-cli/README.md)
- [Threat model and key handling](docs/security/threat-model.md)

## Phase 2B verification

Phase 2A is merged as `c15a2dc`. Its existing archive behavior remains covered by the workspace suite. The new Python-generated v1 fixture is recovered by Rust and the Rust writer reproduces the fixture exactly. The Python reader also recovers a Rust-written v1 archive. The Phase 1 codec fixtures remain byte-for-byte unchanged.

Independent verification uses python-chess 1.11.2, PyNaCl 1.6.2 (libsodium), Python Zstandard 0.25.0, and BLAKE3 1.0.8. Six golden archives cover both revisions, including an encrypted empty archive and a compressed encrypted archive with a partial final chunk. The reference confirms archive wire fields, authenticated AAD and manifest bytes, interop in both directions, and wrong-key rejection. Rust also passes the published XChaCha20-Poly1305 vector, exact-length and malformed-stream decompression tests, image/PDF/ZIP recovery, and no-clobber tests after a late frame failure. [Primitive vector](https://www.ietf.org/archive/id/draft-irtf-cfrg-xchacha-03.txt)

The patched Windows, Linux and macOS matrix passed stable Rust and Rust 1.85 workspace checks and 52 default tests. Linux ran the original Phase 1 independent suites, including 2,381 frame comparisons and 17 malformed fixtures, and the archive differential test. The AddressSanitizer run passed ten targets with 6,377,853 executions in 130 reported seconds and no findings. Both Rust lockfiles passed against 1,728 RustSec advisories, and Gitleaks passed. The documentation check verified 364 relative links. The initial audit flagged zstd 0.13.3. The final lockfiles pin patched 0.13.6, and the code creates a fresh compression or decompression context per chunk. [Platform checks](https://github.com/KanishJebaMathewM/KnightfallDB/actions/runs/53177534912) · [Fuzz and audit](https://github.com/KanishJebaMathewM/KnightfallDB/actions/runs/53177535041) · [RustSec advisory](https://rustsec.org/advisories/RUSTSEC-2026-0391)

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
cargo build --workspace --release --locked
cargo +1.85.0 check --workspace --all-targets --locked
cargo +1.85.0 test --workspace --locked
cargo test -p knightfall-chess --locked perft -- --nocapture
cargo test --workspace --locked python_chess -- --ignored --nocapture
python -m pip install -r crates/knightfall-format/fixtures/reference-requirements.txt
cargo test -p knightfall-format --locked independent_archive_differential -- --ignored --nocapture
cargo run --release --locked -p knightfall-format --example profile_benchmark
cargo test -p knightfall-format --release --locked profile_stage_benchmark -- --ignored --nocapture
```

Local Windows checks use the GNU toolchain. The CLI compressed and encrypted a synthetic 1 MiB file into one 1,056-byte archive with four chunks, recovered all bytes as verified by `fc.exe /b`, and refused a wrong key without creating the destination. On 10 MiB of zeros, raw was 45,086,896 bytes, Zstandard was 6,848 bytes, encryption alone was 41,652,606 bytes, and Zstandard with encryption was 9,392 bytes. The [Phase 2B benchmark](benchmarks/codec/archive-profiles.md) records stage timing, pipeline throughput, compression, actual storage sizes, and sampled working sets.

Phase 2C remains gated on review and merge. Preserve the two draft revisions and require verified immutable receipts, durable publication, and crash-recovery tests when introducing the filesystem storage layer and redb catalog.

# Phase 2A status

The revision-1 `.kfdb` format crate is implemented in draft form. It provides a 40-byte header,
contiguous canonical game frames, 64-byte manifest entries and a 56-byte footer. It validates
fixed little-endian fields, revisions, feature flags, reserved bytes, chunk relationships,
manifest offsets, block contiguity, the header/manifest BLAKE3 digest and recovered chunk digests.
It can inspect, verify, decode complete archives, decode one chunk and recover byte ranges.

The implementation supports powers-of-two target chunks from 64 KiB through 1 MiB. The wire
draft permits 64 KiB through 16 MiB, but 2 MiB–16 MiB configurations are rejected by the
implementation until codec budgets and memory measurements support them. The CLI exposes
`archive encode`, `inspect`, `verify` and `decode`. Existing output paths are preserved.

GNU stable formatting and warning-denied workspace Clippy pass. Archive tests cover empty
payloads, 1 byte, chunk boundaries, two-chunk boundaries, partial finals, corruption, trailing
bytes and no-clobber extraction. Full cross-platform CI, release benchmarks and independent
Python fixture campaigns remain before a stability claim.

Chess encoding is not encryption. BLAKE3 detects accidental corruption but does not authenticate
a malicious archive. The current profile is uncompressed and unencrypted.

## Phase 2A 10 MiB local baseline

One repeated-release run encoded and recovered 10 MiB of zero bytes with a 256 KiB target chunk
size on Windows 10 Pro 64-bit, Rust 1.100.1 GNU, and an Intel Core i3-5005U. The source and
recovered SHA-256 values matched:

- Payload: 10,485,760 bytes
- Archive: 45,086,896 bytes
- Storage amplification: 4.299x
- 40 chunks
- Encode: 19.103 seconds
- Verify: 21.985 seconds
- Decode: 20.599 seconds

This is a single local zero-data measurement, not a representative throughput guarantee or
cross-platform benchmark. It does not include memory peak, high-entropy data, filesystem
synchronization separation or a repeated statistical sample.

# Phase 1E status

Phase 1E adds bounded coverage-guided fuzzing, seeded Rust properties, expanded independent frame comparisons, and targeted performance and memory changes. The binary paths use one game of transient state instead of collecting a second normalized-move representation. The move adapter visits canonical destination buckets in numeric order and reuses its move buffer. Draft codec 1/1 and the existing golden bytes are the comparison contract.

- [Benchmark and storage capacity study](benchmarks/codec/hardening.md)
- [Fuzzing and crash reproduction](fuzz/README.md)
- [Codec resource safety review](docs/security/codec-review.md)
- [Independent chunk processing design](docs/architecture/parallel-codec.md)
- [Decision to retain draft codec status](docs/adr/0018-codec-compatibility-readiness.md)

## Phase 1E verification

Stable Windows GNU and Rust 1.85 GNU passed the 39 default workspace tests, comprising the existing chess and CLI tests, the codec tests, and 417 seeded property cases within one test. Local checks also passed formatting (including the isolated fuzz workspace), Clippy, locked debug and release builds, standalone perft, and the independent references. The hosted Windows, Linux and macOS matrix verified stable and Rust 1.85. The Linux Python reference matched 2,381 canonical frames totalling 155,452 bytes, and both implementations rejected 17 shared malformed frames. Three new golden frames cover legal castling, en passant and promotion while the Phase 1D fixtures stay byte-for-byte unchanged. The existing exhaustive move-word check remains active.

The hosted [AddressSanitizer campaign and audits](https://github.com/KanishJebaMathewM/KnightfallDB/actions/runs/53161011307) executed 5,904,718 inputs across eight targets in 104 seconds of reported fuzzing, with no crashes or sanitizer findings. The job passed RustSec audit on both lockfiles against 1,728 loaded advisories. Redacted Gitleaks scans passed for repository history and the staged diff, and the hosted scan found no leaks. The local Markdown check verified 337 relative targets. See the [campaign statistics](fuzz/README.md#initial-campaign).

The stable workspace introduces no dependencies. The isolated fuzz workspace pins libfuzzer-sys 0.4.12, licensed under `(MIT OR Apache-2.0) AND NCSA`. Its build and support crates have permissive options reflected in the locked metadata. The RustSec and cargo-fuzz binaries are tooling. Proptest 1.6.0 is MIT/Apache-2.0 and declares Rust 1.65; the project uses seeded standalone properties so the stable workspace can keep its existing dependency tree. Criterion 0.5.1 is MIT/Apache-2.0 and leaves its Rust floor undeclared; the `Instant` harness supplies the repeated measurements and per-stage timing required here.

```sh
cargo fmt --all -- --check
cargo fmt --manifest-path fuzz/Cargo.toml --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
cargo build --release --locked --workspace --examples
cargo build --release --locked --workspace
cargo test -p knightfall-chess --locked perft -- --nocapture
cargo test --workspace --locked python_chess -- --ignored --nocapture
cargo +1.85.0 check --workspace --all-targets --locked
cargo +1.85.0 test --workspace --locked
cargo metadata --manifest-path fuzz/Cargo.toml --locked --format-version 1
```

Local Windows-validation commands select `+stable-x86_64-pc-windows-gnu` and `+1.85.0-x86_64-pc-windows-gnu`. The fuzz and audit reproduction commands are in the fuzz guide and workflow. [Hosted platform checks](https://github.com/KanishJebaMathewM/KnightfallDB/actions/runs/53161011234)

The release benchmark verified all six data classes and workloads through 1 MiB. At 1 MiB, Phase 1E recovered and encoded approximately 93?115 kB/s end to end without changing the measured 3.972?4.300? framing expansion. The controlled 64 KiB comparison measured 2.56?2.99? higher direct round-trip throughput for the tested samples. The Windows 1 MiB zero-filled CLI comparison measured a 23.9% reduction in peak encode working set and 33.7% in peak decode working set, with identical output files and frames. The worker experiment measured 2.211? speedup at four workers on the host, with fixed ordinal output. See the [full performance and scalability report](benchmarks/codec/hardening.md).

Phase 2 archive engineering can build against this versioned draft after Phase 1E review and merge. Production compatibility, authenticated integrity, and durability require archive-level evidence. Phase 2 remains unstarted.

## Phase 1D validation

The [draft binary game frame](docs/specifications/game-framing.md) is implemented for codec 1/1. The frame stores little-endian game and ply counts and packed normalized move words. The caller supplies the byte length, codec version, and fixed termination profile. The parser checks available frame bytes, structural fields, allocation limits and replay budgets. Public parsing and decoding validate legal and encodable ranks, required game boundaries, final zero padding and full consumption. The CLI writes or reads one bounded block and requires a new output path.

### Verification

Windows GNU with stable Rust 1.100.1 passed formatting, Clippy with warnings denied, all 37 default workspace tests, perft, locked debug and release builds, and all four independent Python reference tests. Rust 1.85.0 passed the locked all-targets workspace check and all 37 default tests. The [hosted CI matrix](https://github.com/KanishJebaMathewM/KnightfallDB/actions/workflows/ci.yml) covers Windows, Linux and macOS, with the independent Python comparison on Linux.

All 65,536 move words were checked. The 20,480 structurally valid words packed back exactly, 32,768 were rejected for bit 15, and 12,288 for promotion codes 5?7. Pinned python-chess 1.11.2 independently matched 331 canonical frames (16,968 serialized bytes) and rejected the 17 shared malformed fixtures. The frame tests also validate lengths, caps, illegal moves, non-encodable ranks, bad boundaries, truncation, padding and trailing bytes through public entry points. Deterministic truncation, single-bit mutations, inserted and removed words, a reordered multi-game frame and 1,024 seeded random buffers exercise rejection or canonical re-encoding for accepted frames. Six [draft binary golden fixtures](crates/knightfall-codec/fixtures/README.md) preserve payloads, move sequences and exact wire bytes.

Reproduce from the repository root. Local Windows validation used `+stable-x86_64-pc-windows-gnu` and `+1.85.0-x86_64-pc-windows-gnu`. See the [development guide](docs/development/guide.md).

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
cargo build --workspace --release --locked
cargo test -p knightfall-chess --locked perft -- --nocapture
cargo test --workspace --locked python_chess -- --ignored --nocapture
cargo +1.85.0 check --workspace --all-targets --locked
cargo +1.85.0 test --workspace --locked
cargo tree --workspace --locked
cargo run --release --locked -p knightfall-codec --example frame_benchmark
```

The release [CLI demonstration](crates/knightfall-cli/README.md) encoded the 19-byte `Hello KnightfallDB!` sample into a 74-byte frame, reloaded it, and recovered all 19 bytes. Windows `fc.exe /b` found no differences. The frame contains one game, 34 plies, and 3.895? the original size. [Release measurements](benchmarks/codec/binary-framing.md) verified the size formula and successful file-independent round trips through 1 MiB. At 1 MiB, frames measured 4.300? for zeros and 3.972? for xorshift32 input. These are single-run measurements.

The CLI now links the existing codec crate. The dependency tree introduces no new external packages, and the existing MIT notices and project AGPL-3.0-only license apply.

## Phase 1E handoff

After Phase 1D review and merge, fuzz structure and semantic replay, expand cross-platform fixture coverage, profile before optimizing, and assess the draft compatibility boundary. Keep structural validity and successful replay distinct from corruption detection, authentication, and confidentiality. Strict FIDE dead-position handling, PGN interoperability, and the full archive container remain open.

### Prior work

The [in-memory codec](crates/knightfall-codec/README.md) encodes bounded byte slices into ordered standard-chess games under draft ID 1, revision 1. Replay recovers the bytes from legal move ranks. It validates empty input, forced moves, resets at terminal outcomes, final padding, and complete payload consumption. Resource controls bound payload lengths, game and move totals, logical representation size and decode work. The codec uses the existing chess adapter and introduces no external dependencies.

### Phase 1C validation

Windows GNU with stable Rust 1.100.1 passed formatting, warning-free Clippy, the locked debug and release workspace builds, and 30 default tests. The separately invoked perft test passed. Rust 1.85.0 passed the locked all-targets workspace check and all eight default codec tests. The three independent suites passed with pinned python-chess 1.11.2. The new suite matched and replayed 331 payloads in both directions across 342 games and 7,480 plies, including 23 forced plies. Six [draft fixtures](crates/knightfall-codec/fixtures/README.md) cover empty, single-byte, padded, binary, text and multi-game round trips. Public decode tests reject illegal moves, non-encodable ranks, trailing data, premature and missing resets, truncation, nonzero padding, unsupported metadata and exhausted budgets.

Reproduce from the repository root. On Windows without the MSVC linker, select the GNU toolchains described in the [development guide](docs/development/guide.md).

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
cargo build --workspace --release --locked
cargo test --workspace --locked python_chess -- --ignored --nocapture
cargo test -p knightfall-chess --locked perft -- --nocapture
cargo +1.85.0 check --workspace --all-targets --locked
cargo +1.85.0 test -p knightfall-codec --locked
cargo run --locked --release -p knightfall-codec --example round_trip
cargo run --locked --release -p knightfall-codec --example round_trip -- --benchmark
```

The demonstration recovered all 19 bytes of `Hello KnightfallDB!` from one game with 34 plies. The [release measurements](benchmarks/codec/README.md) include generated payloads through 1 MiB. The hosted Windows, Linux and macOS matrix and the Linux Python reference step track results on [GitHub Actions](https://github.com/KanishJebaMathewM/KnightfallDB/actions/workflows/ci.yml).

The standard-chess adapter now supports [bounded game replay](docs/specifications/game-lifecycle.md). It tracks canonical move history, exact repetition and an independent halfmove clock, and preserves state on rejection. The draft profile ends games on mate, stalemate, proven deadness for three elementary material classes, fivefold repetition or 150 halfmoves. Its 256-ply limit also ends replay administratively. See [ADR 17](docs/adr/0017-dead-position-termination.md) for the proof and unresolved FIDE dead-position cases.

### Phase 1B validation

On Windows, formatting, Clippy with warnings denied, the locked build, all 22 default tests, both differential tests and the standalone perft regression passed with stable Rust 1.100.1 and the GNU toolchain. The Rust 1.85.0 all-targets workspace check passed. MSVC testing stopped because the local linker was unavailable. The documentation check verified 79 local links. Gitleaks found no secrets in the staged change or existing history.

The Phase 1A move-set comparison passed for 17 curated FENs and 2,249 positions across 24 deterministic histories, with the history positions checked through both FEN loading and replay. Initial perft matches through depth 4 and Kiwipete through depth 3.

The Phase 1B python-chess 1.11.2 harness compares identity fields, legal en passant, castling rights, elapsed plies, the independent halfmove clock, repetition and the selected outcome after every accepted move. It compared 57 curated snapshots and 13,688 snapshots across 67 complete standard-start histories. The histories ended at 32 administrative cutoffs (31 at ply 256), 24 proven dead positions, six checkmates, four stalemates and one fivefold repetition. Curated histories exercised the 150-halfmove draw and its precedence against mate, stalemate and fivefold repetition. The independent mate enumeration checked 30,660 bishop and 18,448 knight placements in check. See the [adapter guide](crates/knightfall-chess/README.md) for reproduction instructions and [GitHub Actions](https://github.com/KanishJebaMathewM/KnightfallDB/actions/workflows/ci.yml) for Windows, Linux and macOS CI.

The runtime dependencies remain cozy-chess 0.3.4 and cozy-chess-types 0.2.2 under MIT. The CLI and core crate do not link them. See the [third-party notices](THIRD_PARTY_NOTICES.md).

### Repository documentation update

The repository map records 58 planned component directories and their boundaries. Cargo still builds exactly three workspace members, with the same dependencies and Phase 1A and 1B source and tests. On Windows GNU, formatting, Clippy, the locked build, 22 default tests, both independent reference suites, and the Rust 1.85 all-targets check passed. The documentation review checked 271 local links and parsed three Mermaid diagrams. Local MSVC still requires an installed C++ linker.
