# Identity and authorization

**Status** — Planned · Phase 7

Resolves identities, tenant membership, grants and scoped API keys at the service boundary. Codec and persistence primitives receive inputs already scoped by their callers.

- **Planned dependencies** — A reviewed OIDC client and control-plane metadata.
- **Interface** — Resolve a principal, authorize a project operation, and issue or revoke scoped credentials.
- **Verification** — Exercise cross-tenant denial, expiry, revocation and credential redaction.

[Design reference](../../docs/security/threat-model.md) · [Related contract](../../docs/api/rest.md)
