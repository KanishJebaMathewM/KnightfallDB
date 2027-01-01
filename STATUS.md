# Phase 1E status

Phase 1E adds bounded coverage-guided fuzzing, seeded Rust properties, expanded independent frame comparisons, and targeted performance and memory changes. The binary paths use one game of transient state instead of collecting a second normalized-move representation. The move adapter visits canonical destination buckets in numeric order and reuses its move buffer. Draft codec 1/1 and the existing golden bytes are the comparison contract.

- [Benchmark and storage capacity study](benchmarks/codec/hardening.md)
- [Fuzzing and crash reproduction](fuzz/README.md)
- [Codec resource safety review](docs/security/codec-review.md)
- [Independent chunk processing design](docs/architecture/parallel-codec.md)
- [Decision to retain draft codec status](docs/adr/0018-codec-compatibility-readiness.md)

The Phase 2 archive work remains gated on review and merge of this phase.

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
