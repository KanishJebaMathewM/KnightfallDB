# ADR 21 · Immutable object identity and filesystem publication

Status — Phase 2C draft.

Allocate opaque, random object IDs, scoped to a persistent random provider identity. Use an exclusive staging file and an atomic no-replace hard link. Issue a receipt only after the configured sync path and verification of the linked file bytes. Store exact frame lengths and an unkeyed BLAKE3 encoded-byte digest in receipts for corruption detection. Receipt validation depends on the configured provider and its trust boundary. Content equality does not determine path allocation.

Expose separate process-crash and Linux directory-synchronized levels. Publish only within the chosen mode and refuse the stronger mode when unsupported. Model hardware power-loss evidence separately in Phase 2D. See the [platform contract and scope](../specifications/storage.md#publication-and-durability).
