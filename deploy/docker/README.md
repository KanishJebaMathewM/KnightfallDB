# Container image

**Status** — Planned · Phase 7 and 10

Packages the server once a deployable binary exists and defines safe runtime ownership and filesystem requirements.

- **Planned dependencies** — The Rust server build and a reviewed container base image.
- **Interface** — Reproducible image build and documented startup and health behavior.
- **Verification** — Smoke-test non-root operation, read-only image layers and persistence across replacement.

[Design reference](../../docs/operations/self-hosting.md) · [Related contract](../../docs/security/threat-model.md)
