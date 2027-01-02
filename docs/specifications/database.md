# Proposed embedded database contract

## Catalog and rows

Use immutable tenant, database, table, row and column IDs. Names are validated, scoped, and resolved through a catalog snapshot. Start with ASCII identifier names and case-sensitive API lookup. SQL resolves quoted exact names and folds unquoted names to lower ASCII. Store ordered column descriptors, nullability, defaults, constraints, and schema version in versioned catalog records. Row keys include project, table, and immutable row ID. A row version stores schema ID, commit ID, and codec reference or inline encoded bytes. Index entries use type-aware ordered keys and update in the same catalog transaction as row changes.

Use a strict MessagePack array [row-format revision, schema version, column values in descriptor order]. Bind counts and sizes to schema and project limits. A single writer must choose the shortest legal integer/string/binary length prefix and encode floating-point as binary64. Require exact descriptor count, no trailing input, and no extension values unless the row revision defines them. Lengths are checked before creating allocations. Codec transforms the full canonical record. Catalog format, schema versions, row format, and codec revision evolve independently.

| Type | Storage and behavior |
| --- | --- |
| Boolean | MessagePack boolean with no numeric coercion |
| Integer | Signed i64 semantic range and checked arithmetic |
| Float | Finite binary64, canonical positive zero, reject nonfinite values |
| Decimal | Signed scaled i64 with schema precision 1–18 and 0 ≤ scale ≤ precision, reject overflow and inexact scale conversion |
| Text / binary | Valid UTF-8 or arbitrary immutable bytes, ordered lexicographically by bytes, no normalization |
| Date / timestamp | Signed days since 1970 or signed UTC microseconds since epoch, timezone offsets normalized at API boundary |
| JSON | Deferred until duplicate-key, numeric, canonicalization, and comparison rules are specified |

Null uses MessagePack nil. Missing write fields may use a constant default, while explicit null must pass nullability. SQL predicates use three-valued logic, and WHERE retains true. A primary key is unique and non-null. Initial unique indexes allow multiple nulls. Support checks only over an explicitly typed deterministic expression subset after CRUD. Defer foreign keys and cascading writes until cross-table constraint behavior is specified. Schema migrations publish new descriptors transactionally. Lazy conversion is safe only when explicit and lossless. Index rebuilds must validate a catch-up or exclusive writer strategy. Failed migrations leave the old schema readable.

## Transactions and history

The initial engine is single-node. Read transactions pin one committed catalog version for the request or query. A single logical write transaction checks the observed row or object head, applies record and index changes, and publishes a new monotonically ordered commit. A stale observed version produces a conflict. Revalidate any uniqueness, quota, or schema preconditions under the writer boundary. Visible committed data uses the documented durable provider configuration. No distributed transaction or long-running read/write transaction API is proposed for this phase.

Delete records with tombstones and release physical data only after retention, lease, backup, and snapshot rules permit. Restore validates and references the target version in a new commit with a current schema selection. Historical reads identify their pinned version. Future branches need explicit ancestry, schema conflict rules, and per-row merge semantics. Chess move history does not carry database version semantics.

## Query execution

Bind a DataFusion session to one project and snapshot, exposing only authorized tables and columns through custom Arrow table providers. Accept a single read-only SELECT with filters, projections and limits first. Add allowlisted aggregates and joins after memory and correctness tests. Reject DDL, mutation, external table creation, arbitrary providers, file/URL readers, and unreviewed functions. Verify prepared parameter types and safe casts. Authorization predicates must be applied independently of user predicates.

Use index and pruning hints only for filters they reproduce with identical null/collation semantics. Report inexact pushdown and reapply residual filters in execution. Projection trims Arrow materialization even when decoding requires a whole row. Execute against bounded batches, deadline, spill limits, result rows and encoded work. Cancel when the connection closes or when an authorized cancellation reaches the query. Prove snapshot visibility across scans and joins. See [DataFusion SQL reference](https://datafusion.apache.org/user-guide/sql/index.html) for upstream capabilities and [REST contract](../api/rest.md) for the public subset.

## Local storage foundation

The [Phase 2C catalog](storage.md) implements resource heads, expected-head publication, immutable versions and read snapshots. The typed schema, SQL, and mutation contracts in this proposal remain later phases.
