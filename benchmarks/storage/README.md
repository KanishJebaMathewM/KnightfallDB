# Storage benchmarks

**Status** — Planned · Phase 2 onward

Measures durable writes, manifest publication, reads and recovery on supported providers.

- **Planned dependencies** — Filesystem provider or another conforming adapter, catalog and fixture data.
- **Interface** — Cold and warm read timings, commit latency and recovery measurements.
- **Verification** — Record durability settings and verify all bytes and manifests after the run.

[Design reference](../../docs/operations/self-hosting.md) · [Related contract](../../docs/benchmarks/methodology.md)
