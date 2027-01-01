# Phase 1B status

The standard-chess adapter now supports [bounded game replay](docs/specifications/game-lifecycle.md). It tracks canonical move history, exact repetition and an independent halfmove clock, and preserves state on rejection. The draft profile ends games on mate, stalemate, proven deadness for three elementary material classes, fivefold repetition or 150 halfmoves. Its 256-ply limit also ends replay administratively. See [ADR 17](docs/adr/0017-dead-position-termination.md) for the proof and unresolved FIDE dead-position cases.

## Verification

On Windows, formatting, Clippy with warnings denied, the locked build, all 22 default tests, both differential tests and the standalone perft regression passed with stable Rust 1.100.1 and the GNU toolchain. The Rust 1.85.0 all-targets workspace check passed. MSVC testing stopped because the local linker was unavailable. The documentation check verified 79 local links. Gitleaks found no secrets in the staged change or existing history.

The Phase 1A move-set comparison passed for 17 curated FENs and 2,249 positions across 24 deterministic histories, with the history positions checked through both FEN loading and replay. Initial perft matches through depth 4 and Kiwipete through depth 3.

The Phase 1B python-chess 1.11.2 harness compares identity fields, legal en passant, castling rights, elapsed plies, the independent halfmove clock, repetition and the selected outcome after every accepted move. It compared 57 curated snapshots and 13,688 snapshots across 67 complete standard-start histories. The histories ended at 32 administrative cutoffs (31 at ply 256), 24 proven dead positions, six checkmates, four stalemates and one fivefold repetition. Curated histories exercised the 150-halfmove draw and its precedence against mate, stalemate and fivefold repetition. The independent mate enumeration checked 30,660 bishop and 18,448 knight placements in check. See the [adapter guide](crates/knightfall-chess/README.md) for reproduction instructions and [GitHub Actions](https://github.com/KanishJebaMathewM/KnightfallDB/actions/workflows/ci.yml) for Windows, Linux and macOS CI.

The runtime dependencies remain cozy-chess 0.3.4 and cozy-chess-types 0.2.2 under MIT. The CLI and core crate do not link them. See the [third-party notices](THIRD_PARTY_NOTICES.md).

## Repository documentation update

The repository map records 58 planned component directories and their boundaries. Cargo still builds exactly three workspace members, with the same dependencies and Phase 1A and 1B source and tests. On Windows GNU, formatting, Clippy, the locked build, 22 default tests, both independent reference suites, and the Rust 1.85 all-targets check passed. The documentation review checked 271 local links and parsed three Mermaid diagrams. Local MSVC still requires an installed C++ linker.

## Phase 1C handoff

Validate canonical rank mapping against the lifecycle, then build bounded chunk framing and independent decode fixtures for resets, padding, malformed inputs and payload exhaustion. Keep the profile identifier and 256-ply limit explicit in compatibility proposals. Strict FIDE adjudication and PGN interoperability remain open. Binary encoding, game-history framing, archives, persistence, SQL, API, authentication, encryption and Studio remain planned.
