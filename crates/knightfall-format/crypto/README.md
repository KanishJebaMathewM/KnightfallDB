# Encryption transforms

**Status** — Planned · Phase 2

Applies authenticated encryption for archive profiles that require it. Authenticated metadata and key references cross this boundary. Authorization and key provisioning belong to the host.

- **Planned dependencies** — A maintained XChaCha20-Poly1305 implementation and a host key-provider interface.
- **Interface** — Seal or open a bounded chunk with explicit associated data and key reference.
- **Verification** — Run known-answer, tamper and wrong-key tests and verify that callers release bytes only after authentication.

[Design reference](../../../docs/security/threat-model.md) · [Related contract](../../../docs/adr/0012-transform-boundaries.md)
