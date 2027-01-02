# Threat model and security design proposal

Assets include tenant data, authority to update the catalog, archive authenticity, credential material, and service availability. Threat actors include untrusted archive authors, external callers, malicious tenant members, compromised dependencies or hosts, and operators with misconfigured storage. Data crosses boundaries at request authentication, project authorization, archive parsing, workers, provider I/O, telemetry, and backup/restore.

| Threat | Proposed control and verification |
| --- | --- |
| Malformed moves, sizes, offsets or integer overflow | Checked lengths and arithmetic, bounded replay, allowlisted versions, malformed corpus and fuzzing |
| Decompression bombs and CPU starvation | Per-chunk size and work budgets, expansion limits and bounded worker admission, cancellation, per-tenant ingress and concurrency tests |
| Chunk substitution, replay or manifest tampering | Authenticate manifest and bind chunk AAD to immutable archive ID, ordinal, format revisions, expected lengths and transform flags. Reject generation replay on mutable heads. Test swapped chunks and stale generations. |
| Unauthorized access or cross-tenant IDs | Resolve tenant from principal plus grants, scope catalog keys and storage paths, and test every cross-project lookup including jobs, snapshots and exports |
| SQL exfiltration or injection | Typed parameters, AST/function/provider allowlists, private scratch directories and authorized catalogs. Reject unsafe external paths or sources. |
| File traversal and symlink effects | Internally generated names, confined storage root, safe file APIs, explicit symlink policy and race tests |
| Interrupted writes | Publish only a verified durable manifest. Test interruption and orphan reclamation at every step. |
| Key loss or compromise | Envelope encryption, audited rotation, independent backup and recovery tests. Loss of the only valid key prevents recovery. |
| Dependency compromise | Locked dependencies, review advisories and notices, SHA-pin workflow actions, least-privilege CI, and review update diffs |
| Observability or index leakage | Exclude data payloads, credentials, keys and SQL values from logs. Conventional indexes may reveal indexed values. Restrict audit access and retention. |

Use Google OIDC via a maintained implementation for sign-in. Validate issuer, audience, signature, expiry, state and nonce, and use authorization code with PKCE. Treat issuer plus subject as the user identity. Grant project roles separately. Use TLS for remote access, secure session cookies and CSRF protection for browser state changes. Keep local bootstrap loopback-only with explicit configuration. Control-plane and worker services operate under scoped identities. Check grants again at job execution and download.

Issue API keys once with a public lookup ID and a high-entropy secret from the OS RNG. Store a tagged keyed digest using a server-side secret, compare in constant time, and enforce project, scopes, expiry, revocation and audit metadata. Rotate with a short explicit overlap window. Redact authentication headers and URLs containing signed credentials. Map internal failures to safe public errors with request IDs.

Proposed stored encryption uses a maintained XChaCha20-Poly1305 library. Generate a fresh random data key per archive generation, with a randomly generated 16-byte nonce prefix and an 8-byte unique chunk ordinal in a specified byte order. Never encrypt changed bytes under a reused key/nonce. Persist immutable ciphertext for retries, or generate a new archive generation. Domain-separate chunk and manifest key/nonce use. Bind AAD with an unambiguous binary encoding and authenticate the manifest before using it. Authenticate a whole chunk before releasing decrypted bytes. Allow compression before encryption when it does not combine attacker-controlled and secret material in a length-observable context. BLAKE3 checksums detect ordinary corruption and may identify content within authorized boundaries. SHA-256 is a future interoperability option. Standard chess encoding gives no confidentiality. Server-side SQL sees plaintext and requires access controls.

Encrypt backups, protect wrapped data keys with a separate managed root key, and audit rotation and export. Retention covers replicas, snapshots, caches and backups. Logical deletion precedes eventual reclamation. Define backup purge and legal holds as operational policy. Require security and dependency review, recovery drills, cross-tenant tests and abuse load tests before accepting sensitive production workloads. Report privately per [SECURITY.md](../../SECURITY.md).

## Revision 2 local archive profiles

Clear profiles use an unkeyed integrity digest for accidental damage. Encrypted profiles use XChaCha20-Poly1305 for chunk confidentiality and authentication and a distinct keyed BLAKE3 manifest authenticator. The manifest binds the header, the ordered chunk descriptors and encoded-frame digests. Verify it before selecting chunks. Verify each chunk before decompressing or releasing original bytes. Callers expecting encryption must supply a key and require the encrypted profile.

Archive identity, key hint, lengths, chunk count, algorithms, and game frames are public. Compression can reveal size changes when attacker-controlled bytes share a chunk with secrets. Avoid mixing those inputs or disable compression for that workload. OS-random per-archive nonce prefixes and monotonic ordinals separate chunk nonces. Rotate keys before the operational archive ceiling and retain secure backups; key loss prevents recovery.

Bounded metadata, transform, chess and decompression limits reduce resource exposure. The CLI uses private temporary files and a no-clobber publish step. Use a restricted local directory and appropriate ACLs, especially on Windows. Local compromise, copies in process or filesystem memory, incomplete temporary-file cleanup after machine failure, and durable remote recovery remain outside the current guarantee. Standard primitives are one part of the safety evidence. [Wire and authentication contract](../specifications/container-v2.md)

## Phase 2C filesystem and catalog

The private operator-controlled root is the filesystem trust boundary. The provider checks unexpected file types and path indirection, uses private staging, and verifies each object against its receipt. Operator-controlled redb records expose logical names, versions, profile and encoded lengths. Encrypted archives preserve their existing authentication and confidentiality scope. Catalog entries cannot establish tenant membership or bind archive content cryptographically to a logical name. Retain all versions and avoid destructive reconciliation. [Detailed trust boundary](../specifications/storage.md#layout-and-trust-boundary)
