# ADR 20 · redb and immutable catalog versions

Status — Phase 2C draft.

Pin redb 2.6.4. Its MIT or Apache-2.0 terms fit the project, it declares Rust 1.85, and it fixes page-cache growth present in 2.6.3. The local catalog uses its default v2 format, immediate durability, and explicit two-phase commits. Use redb read snapshots and retain every committed version. The catalog stores original archive manifests with ordered provider references and rechecks the expected resource head inside the writer transaction. No bespoke WAL is needed. [redb 2.6.4](https://docs.rs/crate/redb/2.6.4) · [Durability implementation](https://docs.rs/crate/redb/2.6.4/source/src/transactions.rs) · [Schema](../specifications/storage.md#catalog-schema-revision-1)

An I/O error around commit leaves the request outcome to be determined by a later idempotency lookup. Reopen the catalog if the engine requires recovery. Two-phase metadata commit cannot strengthen the host filesystem's separate object-publication guarantee.
