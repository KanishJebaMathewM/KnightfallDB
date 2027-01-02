# Transactional catalog

`knightfall-catalog` stores immutable resource history, ordered archive frame references, and idempotent publication state in redb. Readers bind to a single committed version before verifying payloads from the provider. The crate coordinates the format and provider contracts. Its codec and filesystem implementations live in their respective crates. [Persisted schema, commit protocol, and recovery](../../docs/specifications/storage.md)
