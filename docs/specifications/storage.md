# Phase 2C local storage draft

The catalog is the publication authority. The filesystem stores only immutable chess frames. Each committed version contains the exact portable archive header, manifest, and footer plus an ordered receipt for each frame. Export rejoins those bytes without regenerating headers, nonce material, digests, or authenticators. No encryption key or duplicate plaintext payload is stored under the root. The only archive assembled during a write is a private, bounded, temporary encoded stream.

## Layout and trust boundary

| Path | Contents |
| --- | --- |
| `provider.id` | Random 16-byte provider identity |
| `locks/root.lock` | Exclusive OS lock held for the lifetime of the provider |
| `catalog/catalog.redb` | Publication metadata and references |
| `objects/<id>` | Published frames with random 128-bit lowercase hexadecimal identifiers |
| `staging/<id>` | Exclusive staging files, including possible interrupted writes |
| `scratch/` | Private delete-on-close encoded archive scratch space |

The operator supplies a new root in an access-restricted local directory. Filesystem paths never derive from namespace or resource names. The provider checks existing ancestors and fixed directories and rejects symbolic links, Windows reparse points, and nonregular object files. The OS lock coordinates cooperating processes. Access restrictions exclude actors who can replace directories or entries during operations, create hard links into the root, or lie about write completion. Network mounts, redirected roots and device paths are outside the supported configuration. A partially initialized root without a valid catalog fails to open.

## Publication and durability

Files use exclusive name creation and bounded writes, then `sync_all`. A no-clobber hard link in the same filesystem is the atomic publication step. The provider verifies the linked file length and encoded BLAKE3 digest before the storage interface issues a receipt. The receipt records provider identity, object ID, length, digest and synchronization level. A persisted receipt is a reference requiring verification against the provider. An object may be physically present even if publication fails or the catalog does not reference it.

| Mode | Implementation |
| --- | --- |
| `process-crash` | Flush file content and metadata and publish a no-clobber link. Windows, Linux and macOS can use this mode on a local filesystem supporting hard links and locks. Directory-entry durability across power loss is outside this mode. |
| `directory-synced` | Also synchronize the destination directory after link creation and synchronize directory entries at initialization. Available on Linux. A directory sync failure prevents acknowledgement. |

The Linux mode uses the platform filesystem's acknowledgement of file and directory sync. Actual power-loss behavior depends on the filesystem, mount, device, and write-cache configuration. Phase 2C does not certify any hardware for power-loss recovery. Windows file-flush success does not establish directory-entry persistence. Phase 2C likewise leaves macOS full-media synchronization and directory ordering for further verification. Unsupported mode requests fail closed. [Linux fsync](https://man7.org/linux/man-pages/man2/fsync.2.html) · [Windows FlushFileBuffers](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-flushfilebuffers)

## Catalog schema revision 1

redb uses its default v2 file format and explicit immediate durability with two-phase commit. The tables below specify the application schema independently of redb's wire representation. Integers inside byte values use little endian except version key suffixes, which are big endian for ordered scans. Table keys defined as redb scalars use redb's corresponding native typed encoding.

| Table | Key | Value |
| --- | --- | --- |
| `meta` | `1` (u8) | Schema revision byte, durability byte, provider ID |
| `heads` | ASCII resource name | redb u64 committed version |
| `namespaces` | First path segment, or `default` | Unit |
| `versions` | Name, NUL separator, big-endian u64 version | Revision byte, u8 header length, u32 tail length, u32 receipt count, u64 archive length, exact header, exact manifest and footer, ordered receipt records, BLAKE3 checksum of preceding record bytes |
| `objects` | Raw 16-byte object ID | Unit. Reachable from a retained version. |
| `operations` | Raw 16-byte operation and idempotency ID | Revision, state byte, u64 generation, u64 expected head, 32-byte request fingerprint, u64 payload length, u64 archive budget, u32 chunk budget, ASCII resource name |

Receipts store a 16-byte ID, u64 encoded length, 32-byte BLAKE3 digest and a durability byte. The provider identity is catalog-wide. Durability values are 1 for process recovery and 2 for directory-synchronized publication. Operation states are 1 pending, 2 committed and 3 cancelled. A committed operation's result version is its expected head plus one. A stale token cannot update a committed or superseded operation. Unknown record revisions fail closed.

A begin transaction checks idempotency and the expected head, and records a generation and limits. Encoding, scratch I/O, immutable publication, and receipt verification occur outside the writer transaction. The commit transaction rechecks the pending record generation and expected head, validates the immutable metadata and receipt relationships, then inserts the version and object references, updates the head and namespace, and marks the operation committed atomically. A successful reply follows the transaction commit. If commit acknowledgement is ambiguous, reopen as needed and retry using the same operation ID and input. Provider listings never resolve logical commit status.

Retries compare name, expected head, profile, chunk size, encryption configuration, and input bytes. A domain-separated BLAKE3 fingerprint is scoped to this provider and operation ID. Encrypted requests use a separate derived key from the supplied archive key. A changed request under the same ID is rejected. An identical pending retry acquires a new generation. Cancellation invalidates the old generation and leaves a persistent record. Changes to source bytes between fingerprinting and encoding fail publication.

Readers resolve the head and version in a single redb read transaction and retain an owned immutable snapshot. Every historical version and its blocks are retained. Reconciliation reports staging and unreferenced object candidates. These observations can overlap with active publication and do not establish deletion safety. An interrupted operation can be inspected by ID and retried or cancelled. No automatic removal follows a failed operation or restart.

## Visibility and limits

Resource names, head and version metadata, profile, visible archive lengths, archive identity and key hint, frame ordering, receipts, and operational records are visible to an operator. Revision 1 also carries an unkeyed original-chunk digest. Revision 2 encrypted archives authenticate original manifest bytes and authenticate and decrypt each frame's transformed payload before release. Catalog names and version positions are local metadata outside archive authentication. Namespaces organize resources and do not carry tenant authorization.

The default catalog limits are 256 MiB original payload, 1 GiB encoded archive scratch space per active publication, 512 KiB archive manifest, 4,096 chunks, 1 MiB serialized version record, four active streamed operations, and up to 4,096 inspection results per request. Provider defaults cap a frame at 8 MiB and staged content at 64 MiB. Library callers can lower those limits. The standalone CLI holds the storage root lock for each invocation and performs one operation at a time. Historic versions and process-crash debris count against available disk space. Phase 2D adds explicit reachability and crash-recovery verification.
