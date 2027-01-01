# Reverse proxy configuration

**Status** — Planned · Phase 7 and 10

Documents TLS termination and forwarded-header trust for self-hosting. Authorization remains the application's responsibility.

- **Planned dependencies** — Caddy or another reviewed proxy and the service HTTP contract.
- **Interface** — TLS endpoints, request limits and explicit forwarded-header policy.
- **Verification** — Verify TLS, request bounds and rejection of untrusted forwarded headers.

[Design reference](../../docs/operations/self-hosting.md) · [Related contract](../../docs/security/threat-model.md)
