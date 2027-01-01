# Storage provider adapters

**Status** — Planned · Phase 2 and 6

Groups adapters to operator-authorized persistence backends. Provider listings and transport metadata never become the authority for committed objects.

- **Planned dependencies** — The storage capability contract and backend-specific libraries.
- **Interface** — Capability discovery, durable writes, bounded reads and cleanup through opaque identifiers.
- **Verification** — Run shared durability, reachability and failure-injection cases against each supported backend.

[Design reference](../docs/adr/0011-authorized-providers.md) · [Related contract](../docs/architecture/system.md)
