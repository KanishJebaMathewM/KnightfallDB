# Roadmap

Every phase depends on the previous phase unless stated otherwise. A phase is complete after its acceptance gate succeeds and results are recorded in STATUS.

| Phase | Deliverable | Acceptance gate and open risk |
| --- | --- | --- |
| 0 Foundation | Workspace, documentation, security design, CI, publication branch | Build/test and review the scaffold. Draft formats may still change. |
| 1A Canonical legal moves | Standard position, normalized generation, validation and replay | Curated and differential move-set comparisons and perft. Candidate move fixtures. |
| 1B Game lifecycle | Exact repetition, automatic termination and bounded standard-game replay | Independently validate the draft termination profile and record cross-platform checks. Strict FIDE deadness remains research. |
| 1C Deterministic in-memory codec | Bounded byte-to-rank mapping and canonical replay | Verify byte-exact round trips, reset and padding semantics, malformed chunks, and independent decoding. |
| 1D Binary game framing | Canonical serialization, bounded parser, and portable file demonstration | Start after Phase 1C review and merge. Verify independent frame equality, malformed frames, and storage amplification. |
| 1E Codec verification | Fuzzing, compatibility review and performance characterization | Validate the framed codec and assess readiness for the archive container. |
| 2A Portable archives | Bounded revision-1 .kfdb encode, inspect and recovery | Preserve Phase 1 bytes and independently verify revision-1 archives. |
| 2B Secure archive profiles | Draft revision 2 with Zstandard and authenticated encryption | Verify both revisions across implementations, test resource limits and authentication, and measure profile costs. |
| 2C Durable local storage | Immutable files, object receipts and redb transactional catalog | Verify crash recovery, publication ordering and byte-identical restore. |
| 3 Streaming and parallelism | Bounded worker queues, resumable jobs, ordered decode, quotas and progress | Measure exact recovery and memory at 100 MiB and 1 GiB. Diagnose stalls, cancellation and output amplification. |
| 4 Embedded database | Catalog, constraints, CRUD, indexes, schema migrations and record versions | Verify atomic constraints, conflict behavior, recovery and migration across schema versions. Limit supported SQL/data types. |
| 5 Query engine | DataFusion/Arrow provider, bounded read-only SELECT, filters, projections, aggregates and joins | Differential reference tests, snapshot consistency, cancellation, and resource/admission tests. Pushdown correctness gates optimization. |
| 6 Object storage | Buckets, multipart sessions, versioned manifests, streaming and range research | Resume safely, enforce quotas, verify versioned byte-identical reads and reclaim after disconnects. S3 compatibility deferred. |
| 7 Developer API | Axum, versioned OpenAPI, principals, OIDC, scopes, keys, isolation, rate limiting | Contract tests, negative cross-tenant tests, idempotency and key revocation verification. No public production before review. |
| 8 Studio and SDKs | SvelteKit, editor, explorer, jobs, analytics, visualization, SDKs and CLI | Exercise end-to-end developer flows, accessibility and data-access controls for visualization. |
| 9 Advanced research | Hybrid tier, history, snapshots, backups, WASM, alternate codecs and providers | Compare measured benefit with pure mode, demonstrate restore and compatibility. Test 10 GiB and consider 100 GiB only if resource budgets justify. |
| 10 Hardening | Fuzz, load and durability testing, cross-platform CI, security review, compatibility and operations | Verified backup restore, independent format compatibility, threat-model review and reproducible benchmarks before release. |

See the [issue plan](docs/development/backlog.md) for reviewable work and [benchmarks](docs/benchmarks/methodology.md) for the experiment protocol.

## Phase 2C and Phase 2D boundary

The Phase 2C draft adds verified immutable storage receipts, redb compare-and-set publication, retained histories and local CLI workflows. Phase 2D starts after review and merge. It adds process-kill and physical durability evidence, transactional reachability and verified garbage collection, and expands stage-resolved benchmark coverage. [Implemented storage contract](docs/specifications/storage.md)
