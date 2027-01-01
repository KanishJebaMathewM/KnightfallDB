# KnightfallDB

**Data beyond conventional storage.**

KnightfallDB is an experimental database and object storage project exploring whether arbitrary bytes can be stored as legal chess move sequences while retaining exact recovery, portability, and predictable resource use. The project combines established reversible encoding and database techniques with a proposed storage engine whose authoritative payloads can be decoded from chess moves.

Phase 1B adds deterministic, bounded game replay and a draft termination profile to the standard-chess adapter. The CLI reports development status. See [STATUS.md](STATUS.md) for verified results and [ROADMAP.md](ROADMAP.md) for release gates. Storage, SQL, authentication, encryption, and the dashboard are planned.

```sh
cargo run --locked -p knightfall-cli -- status
cargo run --locked -p knightfall-cli -- --version
cargo test --locked --workspace
```

The proposed data plane separates a deterministic codec, a versioned binary format, and an embedded catalog. Small encoded records live in transactional storage. Large encoded chunks become visible through a committed manifest. DataFusion reads authorized snapshots via Arrow. The first target is a self-hosted, single-node engine.

| Start here | Purpose |
| --- | --- |
| [Product](docs/product/vision.md) | Use cases, boundaries, deployment, and studio requirements |
| [Architecture](docs/architecture/system.md) | Components, streaming, persistence, and recovery |
| [Chess codec](docs/specifications/chess-codec.md) | Canonical moves, rank mapping, and framing |
| [Chess adapter](crates/knightfall-chess/README.md) | Canonical legal moves, lifecycle API, and independent comparisons |
| [Container](docs/specifications/container.md) | Wire format, manifest, and PGN exchange |
| [Database contract](docs/specifications/database.md) | Catalog, rows, transactions, and analytical queries |
| [REST API](docs/api/rest.md) | Proposed resources, schemas, and retries |
| [Threat model](docs/security/threat-model.md) | Trust boundaries and pre-release controls |
| [Related work](docs/research/related-work.md) | Prior art, integration, and source licenses |
| [Benchmarks](docs/benchmarks/methodology.md) | Capacity estimates and measurement plan |
| [Operations](docs/operations/self-hosting.md) | Durability, backup, restore, and deployment |
| [Decisions](docs/adr/README.md) | Proposed ADRs and review criteria |
| [Development](docs/development/guide.md) | Toolchain, dependencies, and repository layout |

Encoded storage can expand data substantially. Chess encoding provides no confidentiality. File-size support and performance claims require measured evidence. See [CONTRIBUTING.md](CONTRIBUTING.md), [SECURITY.md](SECURITY.md), and the [GNU Affero General Public License v3.0 only](LICENSE).
