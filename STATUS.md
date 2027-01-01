# Phase 1A status

The workspace now includes [knightfall-chess](crates/knightfall-chess/README.md). The adapter starts from standard chess, returns sorted normalized legal moves, validates numeric and positional constraints, and applies moves without mutating the position on failure. The CLI still reports workspace information. The [Phase 0 foundation](https://github.com/KanishJebaMathewM/KnightfallDB/tree/feature/phase-0-foundation) remains available in its original branch. Current development is published on [main](https://github.com/KanishJebaMathewM/KnightfallDB/tree/main).

## Verification

On Windows with Rust stable 1.100.0, formatting passed, and the GNU toolchain passed Clippy with warnings denied, the workspace build and tests. The local MSVC linker was unavailable. The Rust suite covers nine adapter tests and two CLI integration tests. The independent python-chess 1.11.2 run passed against all 17 curated positions and 2,249 sampled positions across 24 deterministic histories. For the histories it checked both direct FEN load and replay. Initial perft matched through depth 4 and Kiwipete through depth 3. Formatting, Clippy, and the reference commands are in the [development guide](docs/development/guide.md) and [adapter guide](crates/knightfall-chess/README.md). Track the Windows, Linux and macOS workflows from [GitHub Actions](https://github.com/KanishJebaMathewM/KnightfallDB/actions/workflows/ci.yml).

Runtime dependencies for the adapter are cozy-chess 0.3.4 and cozy-chess-types 0.2.2 under MIT. The CLI and core crate do not link them. See the [dependency evaluation](docs/adr/0002-legal-move-generation.md) and [third-party notices](THIRD_PARTY_NOTICES.md).

## Phase 1B handoff

Implement a separate game policy that tracks repetition using exact position identity and legal en passant availability, maintains its own halfmove clock, and defines mate, stalemate, draw and administrative cutoff precedence. Resolve the [dead-position profile](docs/adr/0017-dead-position-termination.md) before freezing boundaries or building PGN compatibility claims. Candidate move fixtures are available for tests. Binary encoding, game-history framing, archives, persistence, SQL, API, authentication, encryption and Studio are still planned.
