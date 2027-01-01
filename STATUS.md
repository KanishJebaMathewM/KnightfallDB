# Phase 0 status

The foundation workspace provides `knightfall status`, `knightfall --version`, and `knightfall --help`. The two crates have no third-party Rust dependencies. The linked [architecture](docs/architecture/system.md), [specifications](README.md), [decision records](docs/adr/README.md), [threat model](docs/security/threat-model.md), and [issue plan](docs/development/backlog.md) are the handoff for Phase 1.

## Local verification

Rust stable 1.100.0 on Windows: formatting and Clippy with warnings denied passed. `cargo +stable-x86_64-pc-windows-gnu test --workspace --locked` passed both CLI integration tests, and `cargo +stable-x86_64-pc-windows-gnu build --workspace --locked` passed. The GNU CLI smoke test printed the Phase 0 status. The default MSVC build could not find `link.exe`. CI defines Windows, Linux and macOS validation. See the publication branch for its CI status.

The staged foundation passed internal link, workspace, license, whitespace and Gitleaks checks.

Publication branch: [feature/phase-0-foundation](https://github.com/KanishJebaMathewM/KnightfallDB/tree/feature/phase-0-foundation).

## Open design and implementation

Codec, archives, persistence, SQL, APIs, authentication, encryption, and Studio are planned. Persisted formats are proposals and carry no compatibility commitment. No file-size gate has been tested. Outstanding choices include fully correct dead-position detection, initial chunk sizes and worker budgets, and local provider durability across filesystems.

Start Phase 1 with the cozy-chess adapter and normalized sorted moves from the [codec specification](docs/specifications/chess-codec.md). Add fixtures showing a deterministic initial order, castling, en passant and promotion. Compare against an independent legal move generator before implementing rank mapping or freezing fixtures.
