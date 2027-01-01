# Server assembly

**Status** — Planned · Phase 7

Assembles the API, services, admission controls and provider configuration as a modular monolith. Embedded engine entry points remain usable without HTTP.

- **Planned dependencies** — Tokio, API, authorization, engine modules, configured providers and observability.
- **Interface** — Load validated configuration and manage startup, readiness and graceful shutdown.
- **Verification** — Test startup configuration, shutdown with in-flight jobs, operator access and local deployment.

[Design reference](../../docs/adr/0006-modular-monolith.md) · [Related contract](../../docs/operations/self-hosting.md)
