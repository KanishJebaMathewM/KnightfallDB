# KnightfallDB

> A Rust-powered database and object storage platform designed to encode arbitrary data into chess moves, with parallel processing, lossless recovery, secure storage, SQL queries, developer APIs, and analytics.

KnightfallDB explores whether files and database records can be stored as sequences of legal chess moves and recovered byte for byte. At each board position, a fixed ordering gives every legal move a number. Choosing a move can represent bits. Replaying the same moves in the same order lets a decoder recover those choices. The project pairs this representation with a planned database and object store so applications can work with rows, files, and versions through familiar interfaces.

**Current state** — The Rust chess adapter, bounded game lifecycle, and binary-to-chess codec are implemented. The CLI can save and recover bounded draft game blocks and revision-1 and revision-2 `.kfdb` archives. The draft local storage engine publishes immutable frames and resource history through redb. The database API, network object storage and Studio remain planned. [Verified status](STATUS.md)

## How it works

This is the planned data path. Compression and authenticated encryption depend on the chosen storage profile. Decoding reverses the transforms, authenticates protected chunks, checks output bounds, and verifies integrity before returning recovered bytes.

```mermaid
flowchart LR
    input["Input data"] --> chunks["Bounded chunks"]
    chunks --> compress["Optional compression"]
    compress --> seal["Authenticated encryption when configured"]
    seal --> encode["Parallel chess encoding"]
    encode --> store["Versioned encoded storage"]
    store --> decode["Parallel chess decoding"]
    decode --> restore["Authenticate, decrypt and decompress as applicable"]
    restore --> verify["Verify integrity and reassemble in order"]
    verify --> output["Recovered original bytes"]
```

Moves within a game must be replayed in sequence because each move changes the next position. Independent chunks can be processed in parallel. Once a chunk is framed, its games can be replayed independently from the standard starting position. Workers can finish out of order while the reader restores chunk order. Lossless recovery is the central invariant: `decode(encode(data)) == data`. [Codec draft](docs/specifications/chess-codec.md) · [Container draft](docs/specifications/container.md)

## Why build it?

The project gives systems and information-theory research a concrete workload for testing reversible representations. It separates logical operations such as updating a row or reading a file version from how the bytes are stored. Versioned formats and independent readers could make datasets portable across installations. A familiar CLI, SQL interface, and object API would let developers use those datasets without learning chess.

Encoding can substantially increase storage size and requires CPU work on both reads and writes. KnightfallDB has yet to demonstrate an advantage over conventional databases. Intended uses include structured application data, alternative object storage, portable archives, and versioned research datasets. It can also support database education and experiments in coding capacity and reversibility. The present project is a research implementation for disposable data.

## Features and development status

| Area | Status |
| --- | --- |
| Chess encoding engine | **Implemented.** Bounded byte chunks encode to canonical legal moves and decode byte for byte. Draft binary game frames preserve those moves for portable file round trips. |
| Database service | **Planned.** Typed transactional records, constraints, versioned schemas, snapshots, and a bounded read-only SQL interface. |
| Object storage service | **Planned.** Buckets, resumable uploads, verified downloads, immutable versions, and authorized storage providers. |
| Parallel processing | **Planned.** Bounded encode/decode workers, ordered streaming, and cancellation. GB-scale support depends on measurements. |
| Security and integrity | **Planned.** Authenticated storage profiles, project isolation, scoped keys, and verified restore on supported providers. |
| Developer API and SDKs | **Planned.** A versioned REST API and TypeScript and Python clients. The CLI also encodes, decodes, and inspects draft game blocks. |
| Dashboard and analytics | **Planned.** Studio for projects, SQL, stored objects, jobs, snapshots, and usage metrics. |
| Portability and extensibility | **Draft archives implemented.** PGN export with an integrity sidecar remains planned. Self-hosting comes first. Hosted operation requires additional isolation and operations work. |

Phase 0 established the Rust workspace, CLI, architecture proposals, and CI. Phase 1A added the legal-move adapter and independent move-set comparisons. Phase 1B added exact repetition, the independent halfmove clock, and deterministic game boundaries under `kf-experimental-termination-v1`. Independent python-chess comparisons cover both phases. Complete FIDE dead-position adjudication and PGN interoperability remain open. [Status and validation](STATUS.md) · [Phase 1B CI](https://github.com/KanishJebaMathewM/KnightfallDB/actions/runs/53117223027)

## System architecture

The proposed service is a modular monolith with an embedded engine. Clients enter through the REST boundary, which resolves identity and project permissions. Queries read authorized database snapshots. The catalog controls which payload versions are visible through transactional metadata. The codec accepts bounded bytes or moves, and has no dependency on storage, identity, or networking.

```mermaid
flowchart TB
    app["Developer applications"] --> sdk["TypeScript and Python SDKs"]
    cli["CLI"] --> api
    sdk --> api
    studio["Knightfall Studio"] --> api
    subgraph service["Proposed modular server"]
        api["REST API"] --> auth["Authentication and authorization"]
        auth --> db["Database service"]
        auth --> object["Object storage service"]
        auth --> query["Query engine"]
        query --> db
        db --> catalog["Transactional catalog and snapshots"]
        object --> catalog
        db --> jobs["Bounded parallel worker engine"]
        object --> jobs
        jobs --> format["Archive formats and transforms"]
        format --> chess["Chess codec"]
        jobs --> storage["Payload storage contract"]
        storage --> provider["Encoded payload storage"]
    end
```

[System design](docs/architecture/system.md) · [Repository and dependency map](docs/architecture/repository-map.md) · [Decision records](docs/adr/README.md)

## Technology stack

| Technology | Adoption and role |
| --- | --- |
| Rust | **Integrated.** A portable systems language with ownership and checked types for bounded replay and future parsers. |
| cozy-chess | **Integrated.** Supplies legal move generation behind KnightfallDB's canonical standard-chess interface. |
| redb | **Integrated.** Provides embedded transactions and snapshots for the local metadata catalog. |
| Apache DataFusion and Apache Arrow | **Proposed.** DataFusion supplies SQL planning and execution. Arrow carries columnar batches from authorized snapshots. |
| Rayon and Tokio | **Proposed.** Rayon runs CPU-bound chunk work. Tokio handles request and stream orchestration. |
| Axum and OpenAPI | **Proposed.** Axum supplies the Rust HTTP boundary. OpenAPI makes the versioned contract reviewable and testable across SDKs. |
| Zstandard | **Integrated in revision 2.** Supports bounded compression and exact-length recovery. |
| BLAKE3 | **Integrated.** Checks frame integrity and authenticates encrypted revision-2 manifests with a dedicated key. |
| XChaCha20-Poly1305 | **Integrated in revision 2.** Authenticates independently encoded chunks. |
| SvelteKit and WebAssembly | **Proposed.** SvelteKit supports Studio. WebAssembly could bring portable replay and inspection to browser tools. |

Review proposed dependencies for maintenance, licensing, and compatibility before adoption. [Development guide](docs/development/guide.md)

## Developer experience

**Planned REST workflow.** These examples describe the proposed interface. The server and SDK packages are unpublished.

- Create a project with `POST /v1/projects`. Issue a scoped, expiring key through `POST /v1/projects/{p}/keys`.
- Insert a record through the table's records endpoint, then submit a read-only query such as `SELECT name FROM samples LIMIT 10` to `POST /v1/projects/{p}/query`.
- Start an upload through `POST /v1/projects/{p}/uploads`, send parts, and complete the upload. Recover the original bytes with `GET /v1/projects/{p}/objects/{id}`.
- Read job progress and project metrics through their scoped endpoints or view them in Studio.

[Draft REST and SDK contract](docs/api/rest.md)

## Getting started

Install [Rust stable with rustup](https://rustup.rs/). The workspace is compatible with Rust 1.85, and the checked-in toolchain selects stable. Windows needs the MSVC C++ linker or the Windows GNU toolchain described in the [development guide](docs/development/guide.md).

```sh
git clone https://github.com/KanishJebaMathewM/KnightfallDB.git
cd KnightfallDB
cargo build --workspace --locked
cargo test --workspace --locked
cargo run --locked -p knightfall-cli -- status
cargo run --locked -p knightfall-cli -- --version
```

Run the in-memory demonstration to see the generated coordinate moves, or use `encode-block` and `decode-block` for a file round trip. [CLI guide](crates/knightfall-cli/README.md) ? [Frame specification](docs/specifications/game-framing.md)

```sh
cargo run --locked --release -p knightfall-codec --example round_trip
```

Create and recover a bounded local `.kfdb` archive:

```sh
knightfall archive encode input.bin output.kfdb --chunk-size 262144
knightfall archive inspect output.kfdb
knightfall archive verify output.kfdb
knightfall archive decode output.kfdb recovered.bin
cmp input.bin recovered.bin
```

Supported implementation chunk sizes are 64 KiB through 1 MiB. The initial profile is uncompressed,
unencrypted, and does not authenticate hostile substitutions. See the [archive format](crates/knightfall-format/README.md).

To run the independent reference tests, create and activate a development virtual environment, then run the commands below from the repository root. Use `KNIGHTFALL_TEST_PYTHON` to point the runner at a specific interpreter if needed.

```sh
python -m pip install --require-hashes -r crates/knightfall-chess/fixtures/reference-requirements.txt
cargo test --workspace --locked python_chess -- --ignored --nocapture
```

[Adapter reference](crates/knightfall-chess/README.md) ? [Codec fixtures and reference instructions](crates/knightfall-codec/fixtures/README.md)

## Roadmap and repository structure

**Phase 1E** hardens the draft codec with seeded properties, independent frame verification, and bounded fuzzing. The codec retains the same game-frame bytes. **Phase 2A** implements the revision-1 `.kfdb` archive, structural inspection, semantic verification, chunk range recovery, and safe no-clobber publication. **Phase 2B** added optional compression and authenticated encryption. **Phase 2C** adds local filesystem persistence and a transactional catalog. [Codec compatibility](docs/adr/0018-codec-compatibility-readiness.md) · [Fuzzing](fuzz/README.md) · [Full roadmap](ROADMAP.md)

```text
crates/      Rust workspace and planned engine boundaries
apps/        Studio and documentation site plans
sdk/         TypeScript and Python client plans
codecs/      Alternative profile proposals
providers/  Storage adapter plans
docs/       Specifications, architecture, ADRs, and operating guides
tests/      Shared fixture and cross-component test plans
benchmarks/ Reproducible performance suite plans
fuzz/       Bounded parser test plans
examples/   Planned runnable usage examples
deploy/     Planned self-hosting recipes
scripts/    Contributor automation plans
assets/     Asset and branding guidance
```

The workspace builds `knightfall-core`, `knightfall-chess`, `knightfall-codec`, `knightfall-format`, `knightfall-storage`, `knightfall-filesystem`, `knightfall-catalog`, and `knightfall-cli`. [Complete component inventory](docs/architecture/repository-map.md)

## Contributing

The current engine offers work in chess algorithms, Rust systems programming, differential tests, and documentation. The roadmap also identifies future contributions in database internals, storage and recovery, performance, security engineering, and developer tooling. Use reproducible fixtures and measurements so others can verify the result. [Contributing guide](CONTRIBUTING.md) · [Development guide](docs/development/guide.md)

## Security and licensing

Chess encoding alone provides no confidentiality. The security architecture is under development, and the current project is unsuitable for sensitive or mission-critical workloads. Storage integrations require authorization from the provider. [Security policy](SECURITY.md) · [Threat model](docs/security/threat-model.md)

Licensed under **AGPL-3.0-only**. [License](LICENSE) · [Third-party notices](THIRD_PARTY_NOTICES.md)

## Secure archive profiles

The CLI supports compressed and authenticated encrypted draft revision-2 archives alongside revision 1. Keyed recovery authenticates the manifest and each chunk before releasing plaintext, and decompression uses bounded output. The supplied key is separate from the archive. [CLI commands](crates/knightfall-cli/README.md) ? [Format](docs/specifications/container-v2.md) ? [Security model](docs/security/threat-model.md)

## Store versioned resources locally

```sh
knightfall store init ./data
knightfall store put ./data documents/example input.bin
knightfall store verify ./data documents/example
knightfall store get ./data documents/example recovered.bin
```

The storage catalog supports expected-head updates, idempotent retry, historical reads and portable export. [CLI reference](crates/knightfall-cli/README.md) | [Storage guarantees](docs/specifications/storage.md)
