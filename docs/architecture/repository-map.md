# Repository and component map

[Roadmap](../../ROADMAP.md) defines phase gates. The directories in this inventory reserve responsibility and document test expectations. The workspace includes the local storage contract, filesystem provider and transactional catalog. TypeScript and Python package metadata and deployment recipes will accompany functional components when their phases begin.

## Implemented workspace

| Path | Responsibility | Dependencies |
| --- | --- | --- |
| [`crates/knightfall-core`](../../crates/knightfall-core/src/lib.rs) | Shared version and status metadata | Standard library |
| [`crates/knightfall-chess`](../../crates/knightfall-chess/README.md) | Canonical move ordering, legal replay, and bounded game termination | cozy-chess and its locked type crate |
| [`crates/knightfall-codec`](../../crates/knightfall-codec/README.md) | Deterministic framing and bounded chess replay | knightfall-chess |
| [`crates/knightfall-format`](../../crates/knightfall-format/README.md) | `.kfdb` header, manifest, footer, verification and safe file publication | knightfall-codec, BLAKE3 |
| [`crates/knightfall-storage`](../../crates/knightfall-storage/README.md) | Opaque IDs, storage capabilities and verified receipts | getrandom |
| [`providers/filesystem`](../../providers/filesystem/README.md) | Local staging, immutable files and root locking | knightfall-storage, BLAKE3, fs4, tempfile |
| [`crates/knightfall-catalog`](../../crates/knightfall-catalog/README.md) | Transactional publication, idempotency and read snapshots | knightfall-storage, knightfall-format, redb, BLAKE3 |
| [`crates/knightfall-cli`](../../crates/knightfall-cli/src/main.rs) | Status, version, block commands and `.kfdb` archive commands | knightfall-core, knightfall-codec, knightfall-format |

## Dependency direction

Arrows indicate which interface a component uses. This is the planned design. Runtime assembly selects implementations through these boundaries.

```mermaid
flowchart TD
    clients["CLI, SDKs and Studio"] --> api["REST API"]
    server["Server assembly"] --> api
    server --> providers["Provider implementations"]
    api --> auth["Identity and authorization"]
    api --> query["SQL and Arrow"]
    api --> db["Database service"]
    api --> object["Object service"]
    query --> db
    db --> catalog["Catalog transactions and snapshots"]
    object --> catalog
    db --> jobs["Chunk jobs"]
    object --> jobs
    jobs --> storage["Storage contract"]
    providers --> storage
    jobs --> format["Format and transforms"]
    format --> codec["Codec registry and framing"]
    codec --> chess["Canonical chess and lifecycle"]
```

- The API resolves principal, project and resource scope before invoking engine services. Studio uses the API and the embedded engine remains independent of the UI.
- Query execution reads authorized database snapshots. The catalog owns the transaction that publishes rows, indexes, schemas, and manifest references. The object service has its own upload, retry, and download contract.
- Provider implementations satisfy the storage contract. Server assembly selects adapters, and the storage contract stays independent of provider SDKs. Catalog references control visibility after the provider proves a durable write.
- Jobs coordinate bounded work. Format code calls the codec registry and applies versioned transforms. The codec depends on canonical chess and accepts bounded in-memory inputs, which keeps storage, scheduling, auth and networking outside replay.
- Index policy lives alongside database semantics, and commit mechanics live in the catalog writer. Compression and authenticated encryption are format-profile transforms. These responsibilities have separate documentation and test expectations. Splitting them into more crates requires an implementation need such as independent reuse.

[System architecture](system.md) · [Modular monolith decision](../adr/0006-modular-monolith.md) · [Metadata and payload decision](../adr/0007-metadata-and-payload.md)

## Applications and clients

| Component | Phase | Responsibility |
| --- | --- | --- |
| [`apps`](../../apps/README.md) | 8 | Hosts the outward-facing Studio and documentation site. |
| [`apps/studio`](../../apps/studio/README.md) | 8 | Provides project, table, SQL, storage, job and analytics views. |
| [`apps/docs`](../../apps/docs/README.md) | 8 | Publishes guides and versioned API documentation from the canonical Markdown and future OpenAPI contract. |
| [`sdk`](../../sdk/README.md) | 8 | Groups first-party clients for the versioned REST API. |
| [`sdk/typescript`](../../sdk/typescript/README.md) | 8 | Provides a typed browser and Node client for projects, records, queries, objects and jobs. |
| [`sdk/python`](../../sdk/python/README.md) | 8 | Provides a Python client for the same versioned resources and supports bounded file streaming without loading an entire object in memory. |
| [`examples`](../../examples/README.md) | 1C onward | Collects runnable examples once the corresponding public interface exists. |
| [`examples/encoding`](../../examples/encoding/README.md) | 1C, 1D and 2 | Demonstrates a reversible round trip through the supported codec or archive entry point. |
| [`examples/database`](../../examples/database/README.md) | 4 and 5 | Demonstrates schemas, record mutations, snapshot reads and the supported SQL subset. |
| [`examples/object-storage`](../../examples/object-storage/README.md) | 6 and 7 | Demonstrates resumable uploads and verified retrieval in a local test deployment. |
| [`examples/typescript`](../../examples/typescript/README.md) | 8 | Demonstrates the supported TypeScript SDK in small browser or Node workflows. |
| [`examples/python`](../../examples/python/README.md) | 8 | Demonstrates Python automation using the supported SDK and streamed files. |

## Engine and providers

| Component | Phase | Responsibility |
| --- | --- | --- |
| [`crates/knightfall-codec`](../../crates/knightfall-codec/README.md) | 1C and 1D | Implements deterministic byte-to-move rank mapping, bounded semantic replay, and canonical binary game framing. |
| [`crates/knightfall-format`](../../crates/knightfall-format/README.md) | 2 | Owns the .kfdb container, manifest and bounded reader and writer. |
| [`crates/knightfall-format/compression`](../../crates/knightfall-format/compression/README.md) | 2 | Applies a profile-defined compression transform before encryption and chess encoding. |
| [`crates/knightfall-format/crypto`](../../crates/knightfall-format/crypto/README.md) | 2 | Applies authenticated encryption for archive profiles that require it. |
| [`crates/knightfall-storage`](../../crates/knightfall-storage/README.md) | 2 | Defines durable immutable chunk operations and provider capability requirements. |
| [`crates/knightfall-catalog`](../../crates/knightfall-catalog/README.md) | 2 and 4 | Owns durable metadata, schemas, committed manifests, snapshot pins and commit bookkeeping. |
| [`crates/knightfall-catalog/transactions`](../../crates/knightfall-catalog/transactions/README.md) | 2 and 4 | Keeps version checks and atomic publication in the catalog writer boundary. |
| [`crates/knightfall-db`](../../crates/knightfall-db/README.md) | 4 | Provides schema validation, typed CRUD, constraints and history over catalog snapshots. |
| [`crates/knightfall-db/index`](../../crates/knightfall-db/index/README.md) | 4 | Owns typed ordered keys, uniqueness rules and index rebuilds. |
| [`crates/knightfall-query`](../../crates/knightfall-query/README.md) | 5 | Runs the supported read-only SQL subset over an authorized pinned snapshot. |
| [`crates/knightfall-object`](../../crates/knightfall-object/README.md) | 6 | Owns buckets, multipart upload sessions, conditional publication and verified range downloads. |
| [`crates/knightfall-jobs`](../../crates/knightfall-jobs/README.md) | 3 | Admits chunks under byte and work budgets, schedules processing, and emits ordered results. |
| [`crates/knightfall-auth`](../../crates/knightfall-auth/README.md) | 7 | Resolves identities, tenant membership, grants and scoped API keys at the service boundary. |
| [`crates/knightfall-api`](../../crates/knightfall-api/README.md) | 7 | Maps REST requests and responses to authorized database, object, query and job operations. |
| [`crates/knightfall-metrics`](../../crates/knightfall-metrics/README.md) | 3 and 8 | Defines counters, timings and resource measurements for jobs and storage and supports authorized aggregates for Studio. |
| [`crates/knightfall-wasm`](../../crates/knightfall-wasm/README.md) | 9 | Exposes portable replay or archive inspection to browser and offline tooling. |
| [`crates/knightfall-server`](../../crates/knightfall-server/README.md) | 7 | Assembles the API, services, admission controls and provider configuration as a modular monolith. |
| [`codecs`](../../codecs/README.md) | 9 | Houses proposals, compatibility evidence and fixtures for alternative representations. |
| [`providers`](../../providers/README.md) | 2 and 6 | Groups adapters to operator-authorized persistence backends. |
| [`providers/filesystem`](../../providers/filesystem/README.md) | 2 | Stages payloads under an operator-owned root and publishes immutable files only when platform-specific durability checks pass. |
| [`providers/object-store`](../../providers/object-store/README.md) | 6 | Adapts explicitly authorized remote storage while preserving immutable chunk semantics. |

## Verification and operations

| Component | Phase | Responsibility |
| --- | --- | --- |
| [`tests`](../../tests/README.md) | 1C onward | Groups suites that exercise published contracts across crates or implementations. |
| [`tests/fixtures`](../../tests/fixtures/README.md) | 1C onward | Stores small synthetic inputs shared by compatibility and cross-component tests. |
| [`tests/compatibility`](../../tests/compatibility/README.md) | 1C and 2 | Verifies reader interoperability, revision handling and migration across archived canonical fixtures. |
| [`tests/differential`](../../tests/differential/README.md) | 1C onward | Compares independently specified behavior across codec, database and query boundaries. |
| [`tests/integration`](../../tests/integration/README.md) | 2 onward | Exercises cooperating modules through their public interfaces, starting with format and durable storage. |
| [`tests/recovery`](../../tests/recovery/README.md) | 2 onward | Validates state after interrupted writes, restarts, retry and reclaim operations. |
| [`tests/security`](../../tests/security/README.md) | 2 and 7 | Exercises secure behavior at format and service boundaries, including authenticated reads and tenant isolation. |
| [`tests/end-to-end`](../../tests/end-to-end/README.md) | 3 onward | Runs representative developer workflows through supported entry points, beginning with byte-exact archive recovery and growing to API and Studio. |
| [`benchmarks`](../../benchmarks/README.md) | 1C onward | Holds reproducible measurement harnesses and dataset definitions. |
| [`benchmarks/chess`](../../benchmarks/chess/README.md) | 1C onward | Measures move generation and game replay independently of byte encoding. |
| [`benchmarks/codec`](../../benchmarks/codec/README.md) | 1C onward | Measures rank mapping and framed encode/decode costs on comparable payloads. |
| [`benchmarks/storage`](../../benchmarks/storage/README.md) | 2 onward | Measures durable writes, manifest publication, reads and recovery on supported providers. |
| [`benchmarks/query`](../../benchmarks/query/README.md) | 5 onward | Measures authorized scans, decode cost and SQL throughput on fixed schemas and snapshots. |
| [`benchmarks/streaming`](../../benchmarks/streaming/README.md) | 3 onward | Measures ordered streaming throughput and memory under concurrency, cancellation and slow I/O. |
| [`fuzz`](../../fuzz/README.md) | 1C onward | Runs bounded libFuzzer campaigns over codec and frame APIs with deterministic seed generation. |
| [`deploy`](../../deploy/README.md) | 7 and 10 | Groups deployable recipes once the service has validated startup, storage and operator controls. |
| [`deploy/docker`](../../deploy/docker/README.md) | 7 and 10 | Packages the server once a deployable binary exists and defines safe runtime ownership and filesystem requirements. |
| [`deploy/compose`](../../deploy/compose/README.md) | 7 and 10 | Provides a repeatable local arrangement for the server, persistent data path and optional TLS proxy. |
| [`deploy/reverse-proxy`](../../deploy/reverse-proxy/README.md) | 7 and 10 | Documents TLS termination and forwarded-header trust for self-hosting. |
| [`scripts`](../../scripts/README.md) | 0 onward | Groups reusable automation when commands outgrow a short documented invocation. |
| [`scripts/development`](../../scripts/development/README.md) | 0 onward | Provides repeatable environment and contributor tasks when shared automation is needed. |
| [`scripts/testing`](../../scripts/testing/README.md) | 1C onward | Runs cross-component suites with test-only dependencies and synthetic temporary state. |
| [`scripts/benchmarking`](../../scripts/benchmarking/README.md) | 1C onward | Automates reproducible benchmark runs without mixing estimates and measurements. |
| [`assets`](../../assets/README.md) | 8 onward | Groups reviewed files used by documentation and developer applications. |
| [`assets/branding`](../../assets/branding/README.md) | 8 onward | Holds approved project marks and usage guidance when supplied. |

## Canonical references

| Path | Purpose |
| --- | --- |
| [`.github/`](../../.github/workflows/ci.yml) | Cross-platform CI, issue and PR templates, and dependency updates |
| [`docs/product/`](../product/vision.md) | Intended users, workloads, and Studio scope |
| [`docs/architecture/`](system.md) | System boundaries, ordered streams, commit and recovery protocol |
| [`docs/specifications/`](../specifications/chess-codec.md) | Codec, lifecycle, archive and database contracts |
| [`docs/adr/`](../adr/README.md) | Architecture decisions and validation gates |
| [`docs/security/`](../security/threat-model.md) | Threat model and trust boundaries |
| [`docs/research/`](../research/related-work.md) | Prior work, comparisons and source licenses |
| [`docs/api/`](../api/rest.md) | Proposed HTTP and SDK contracts |
| [`docs/development/`](../development/guide.md) | Toolchain, dependency policy, and contribution workflow |
| [`docs/operations/`](../operations/self-hosting.md) | Self-hosting, durability, backup and recovery |
| [`docs/benchmarks/`](../benchmarks/methodology.md) | Shared measurement protocol and publication requirements |

Current chess fixtures and the independent oracle stay in [the chess crate](../../crates/knightfall-chess/README.md). Future cross-component fixtures live under `tests/`.
