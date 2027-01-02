# System architecture proposal

The proposed server assembles the API, authorization, database and object services, query engine, worker pool and provider adapters in one process. The service boundary resolves principal, project, grants, work budgets and trace context before invoking the engine. The embedded engine can be used locally without HTTP. Object operations and database mutations share storage and the catalog but keep separate service contracts. Queries bind to an authorized database snapshot.

Jobs use the storage and archive format contracts. Provider adapters implement the storage contract and are linked by server assembly. Archive formats compose transforms and the codec registry, and the chess codec uses the canonical chess adapter and game lifecycle. Codec work stays synchronous and independent of I/O, networking and identity. The codec implements [bounded game framing](../specifications/game-framing.md) and takes payload length and profile metadata from its caller. The [repository map](repository-map.md) shows planned dependencies, ownership and phase gates.

## Sources of truth

Pure encoded mode stores authoritative row or object payloads as encoded frames. Catalog, schema, index values, checksums, counters and manifests may use conventional persistence. Small encoded values can join catalog/row writes in one redb commit. Large encoded values use immutable provider objects and transactional references. Hybrid mode would designate a versioned conventional tier as authoritative for current values and encode snapshots asynchronously. Track encoding lag and commit snapshot references only after protection and validation. A derived cache is keyed by tenant, schema, and immutable version, with memory budgets, sensitive-data policy, and eviction. Portable mode exports verified self-contained archives for independent recovery.

## Job flow and bounds

One Tokio reader admits sequential chunks only after acquiring byte and work permits. A dedicated Rayon pool handles transform and chess replay. Workers get bounded input and output budgets and check cooperative cancellation between batches. Completion messages carry ordinal, lengths and digests. A single aggregator processes or persists each completion, advancing the ordered output frontier only when earlier chunks are ready. Bound the admission window by ordinal as well as bytes, and reserve progress for the earliest admitted chunk. Persist retry state and release permits on every path. Blocking providers and codecs must avoid async request executor threads.

Encode pipeline: read → compress if beneficial and permitted → optionally encrypt → chess encode → persist verified immutable block → catalog commit. Decode pipeline: pin manifest → read and bound block → replay chess → verify authentication before release → bounded decompression → verify original length and digest → emit in order. A range request snaps to intersecting chunks and slices verified original bytes. Abort the stream on a later invalid chunk. Make partial-stream failure observable to clients.

An upload session binds tenant, object, idempotency key, input offset and expected lengths/digests. Repeated submissions with identical data may resume or return the existing receipt. Conflicting inputs fail. Pause and cancellation persist state between chunks. A cancelled worker cannot commit after session generation has advanced.

## External chunk commit and recovery

| Step | Durable state and recovery |
| --- | --- |
| Create upload record | Allocate a generation and reserve quota transactionally. Expired leases can be reclaimed after checking references. |
| Stage uniquely identified immutable blocks | Write to a provider-controlled name. A failed write stays invisible. Recovery verifies recorded size and digest before reusing a staged block. Never trust object keys as filesystem paths. |
| Prove provider durability | For local files, flush contents and publish names with platform-appropriate durable directory metadata. Cloud adapters need explicit durability, visibility, and conditional-write guarantees. A failure aborts publication. |
| Publish manifest | One redb write transaction validates project, generation, expected head and durable receipts, inserts manifest and references, and advances object head. A failed transaction leaves unreferenced blocks eligible for recovery. |
| Respond and reclaim | A crash after commit but before response is resolved by looking up the idempotency receipt. Reclamation marks live references from heads, retained versions, uploads and leases. Sweep only after grace period and a transactional reference recheck. |

Pin versions before streaming and keep them reachable until release or a safely bounded lease expires. Stage expensive work outside the writer lock and recheck compare-and-set preconditions inside it. Reclamation must serialize decisions with publication through catalog state so an in-flight writer cannot publish a deletion candidate. Old snapshots and backups retain explicit pins. Compact catalog data during controlled maintenance with recovery verification. See [operations](../operations/self-hosting.md) for backup and deployment and [database semantics](../specifications/database.md) for isolation.

## Implemented local engine

Phase 2C applies the external chunk commit protocol in the local CLI. redb stores versioned metadata with ordered immutable references. Every version remains reachable under an explicit retention policy. The provider exposes the selected synchronization level, and the catalog requires it when opening the root. [Application schema and durability modes](../specifications/storage.md)
