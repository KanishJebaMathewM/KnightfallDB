# Development and dependency policy

Install Rust stable via [rustup](https://rustup.rs/) with Clippy and rustfmt. The declared Rust baseline is 1.85 for edition 2024, with current stable CI. Windows MSVC needs Visual Studio Build Tools with C++ or a compatible GNU Rust toolchain. Run from the repository root.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
cargo run --locked -p knightfall-cli -- status
```

## Layout and proposed dependencies

The live workspace contains three members under `crates/`. Add other crates only when they contain useful behavior or boundaries. Target crates are core, codec, chess, format, storage, catalog, db, query, object, jobs, security, api, cli, wasm and server, each using the `knightfall-` prefix. Studio will live under `apps/studio`, SDKs under `sdk/typescript` and `sdk/python`, and future fixtures and harnesses under `tests/`, `benchmarks/`, and `fuzz/`. Reserve deployment, scripts and examples directories until artifacts exist.

| Layer | Proposed stack and adoption checks |
| --- | --- |
| Codec and record formats | [cozy-chess](https://github.com/analog-hors/cozy-chess) (MIT, with castling adapter), Serde, MessagePack, Zstandard, BLAKE3, and RustCrypto XChaCha20-Poly1305 |
| Storage and queries | [redb](https://github.com/cberner/redb) (MIT or Apache-2.0), [DataFusion](https://github.com/apache/datafusion) and a matching [Arrow](https://github.com/apache/arrow-rs) release (Apache-2.0), plus Apache object_store for approved providers |
| Scheduling and API | Rayon, Tokio, Axum, Tower/Tower HTTP, Serde JSON and Utoipa. Bound CPU/I/O resources independently. |
| Developer tools | Clap when CLI parsing grows, SvelteKit, TypeScript, pnpm, CodeMirror 6, Apache ECharts, optional Rust/WASM, TypeScript and Python SDKs |
| Verification and operations | proptest, cargo-fuzz, Criterion, tracing/OpenTelemetry, Prometheus-compatible metrics, Docker/Compose and Caddy |

The lockfile includes MIT-licensed cozy-chess and cozy-chess-types for the chess adapter. See [third-party notices](../../THIRD_PARTY_NOTICES.md) and the [adapter guide](../../crates/knightfall-chess/README.md) for independent validation. Proposed package versions and full transitive compatibility are adoption work. For each dependency, verify official licensing/NOTICE, maintenance and advisories, Rust versions, portable targets and native build requirements, features, and the dependency tree. Pin the tested lockfile, minimize optional features, and preserve applicable notices. Match DataFusion's Arrow version and keep dependency introduction out of format fixtures unless behavior is covered. Prefer permissively licensed dependencies compatible with the project's AGPL-3.0-only distribution terms. Discuss incompatible or uncertain terms before adoption. Dependabot tracks workflow actions. Dependabot tracks Cargo updates as well.
