# Local Compose deployment

**Status** — Planned · Phase 7 and 10

Provides a repeatable local arrangement for the server, persistent data path and optional TLS proxy.

- **Planned dependencies** — Compose, the project image and optional proxy configuration.
- **Interface** — Start, stop and upgrade the local service with explicit volumes and operator settings.
- **Verification** — Exercise startup order, health, volume recovery and backup restoration.

[Design reference](../../docs/operations/self-hosting.md) · [Related contract](../../docs/adr/0010-self-hosted-first.md)
