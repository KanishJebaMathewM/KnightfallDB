# Product vision and requirements

KnightfallDB explores the cost and correctness of legal chess moves as a reversible storage representation. Target users include systems researchers comparing codecs, developers experimenting with portable archives, and operators evaluating a self-hosted database with encoded payloads and verifiable history.

| Use case | MVP behavior and measure |
| --- | --- |
| Archive arbitrary data | Offline pack and recover through a versioned container, verify exact bytes including empty and high-entropy input |
| Resumable object transfer | Continue validated uploads by chunk, publish once, stream independently verified data in order |
| Structured data | Create typed schemas, use transactional CRUD, then run a bounded read-only SQL subset |
| Inspect stored representation | Export playable PGN with a deterministic sidecar, visualize only authorized moves and metadata |
| Audit and recover | Attribute mutations to tenant/actor and commit, verify backups and restore via a new version |

Require deterministic encoding, explicit resource bounds, single-node durability validated by failure injection, versioned formats, and independently reproducible measurements. Large-file support is gated on verified experiments. The research does not assume superior physical density, distributed ACID, S3 parity, or unlimited storage. Initial release scope is a local encoded object archive before database and service layers. Pure mode persists actual encoded payloads. Hybrid mode and history build on a versioned storage contract.

The first deployment is self-hosted with operator-managed disk, limits, backup and TLS. Hosted mode adds OIDC, organizations, projects, tenant quotas, isolation, audit, and separately managed control-plane storage. Both share the same data-plane contracts.

## Developer studio

The proposed studio includes sign-in, organization/project selection, database/table overview, schema and table editors, SQL workspace, storage explorer, job monitoring, API-key lifecycle, analytics, snapshots/history, import/export, SDK documentation, and project configuration. Surface failures, permissions and current job state near their controls.

Record per-job moves, games, effective bits per move, bytes per game, compression ratio, amplification, queue depth, worker activity, retries, failed chunks, and throughput. Project metrics add storage consumption, request counts and bounded query latency distributions. The chess viewer renders only authorized encoded blocks. Moves are reversible, so raw move access is data access. Gate it with payload permissions and audit it. Never render sample production plaintext in analytics.
