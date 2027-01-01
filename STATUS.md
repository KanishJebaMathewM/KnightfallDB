# Phase 1C status

The [in-memory codec](crates/knightfall-codec/README.md) encodes bounded byte slices into ordered standard-chess games under draft ID 1, revision 1. Replay recovers the bytes from legal move ranks. It validates empty input, forced moves, resets at terminal outcomes, final padding, and complete payload consumption. Resource controls bound payload lengths, game and move totals, logical representation size and decode work. The codec uses the existing chess adapter and introduces no external dependencies.

## Verification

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

## Phase 1D handoff

After Phase 1C review and merge, use the [draft binary layout](docs/specifications/chess-codec.md) to serialize the existing moves and validate bounded binary parsing through the same semantic replay. Keep the payload length and codec metadata in caller-supplied context. Independently verify frame bytes, validate all move words, add malformed-frame coverage, and measure actual serialized size. Phase 1E owns the compatibility gate. The complete archive container, strict FIDE adjudication, PGN interoperability and storage services remain planned.

## Prior verification

The standard-chess adapter now supports [bounded game replay](docs/specifications/game-lifecycle.md). It tracks canonical move history, exact repetition and an independent halfmove clock, and preserves state on rejection. The draft profile ends games on mate, stalemate, proven deadness for three elementary material classes, fivefold repetition or 150 halfmoves. Its 256-ply limit also ends replay administratively. See [ADR 17](docs/adr/0017-dead-position-termination.md) for the proof and unresolved FIDE dead-position cases.

### Phase 1B validation

On Windows, formatting, Clippy with warnings denied, the locked build, all 22 default tests, both differential tests and the standalone perft regression passed with stable Rust 1.100.1 and the GNU toolchain. The Rust 1.85.0 all-targets workspace check passed. MSVC testing stopped because the local linker was unavailable. The documentation check verified 79 local links. Gitleaks found no secrets in the staged change or existing history.

The Phase 1A move-set comparison passed for 17 curated FENs and 2,249 positions across 24 deterministic histories, with the history positions checked through both FEN loading and replay. Initial perft matches through depth 4 and Kiwipete through depth 3.

The Phase 1B python-chess 1.11.2 harness compares identity fields, legal en passant, castling rights, elapsed plies, the independent halfmove clock, repetition and the selected outcome after every accepted move. It compared 57 curated snapshots and 13,688 snapshots across 67 complete standard-start histories. The histories ended at 32 administrative cutoffs (31 at ply 256), 24 proven dead positions, six checkmates, four stalemates and one fivefold repetition. Curated histories exercised the 150-halfmove draw and its precedence against mate, stalemate and fivefold repetition. The independent mate enumeration checked 30,660 bishop and 18,448 knight placements in check. See the [adapter guide](crates/knightfall-chess/README.md) for reproduction instructions and [GitHub Actions](https://github.com/KanishJebaMathewM/KnightfallDB/actions/workflows/ci.yml) for Windows, Linux and macOS CI.

The runtime dependencies remain cozy-chess 0.3.4 and cozy-chess-types 0.2.2 under MIT. The CLI and core crate do not link them. See the [third-party notices](THIRD_PARTY_NOTICES.md).

### Repository documentation update

The repository map records 58 planned component directories and their boundaries. Cargo still builds exactly three workspace members, with the same dependencies and Phase 1A and 1B source and tests. On Windows GNU, formatting, Clippy, the locked build, 22 default tests, both independent reference suites, and the Rust 1.85 all-targets check passed. The documentation review checked 271 local links and parsed three Mermaid diagrams. Local MSVC still requires an installed C++ linker.
