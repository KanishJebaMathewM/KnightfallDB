# Proposed .kfdb container, revision 1

**Implementation status — Draft implementation in Phase 2A.** Rust parsing and bounded file
publication are implemented for codec 1/1. Structurally valid wire target chunk sizes above the
implemented 64 KiB–1 MiB operational range are not accepted by the current implementation.

Use an independently versioned container, initially for one byte stream. The implemented [draft game frame](game-framing.md) is the proposed payload block representation. This draft profile specifies an uncompressed, unencrypted archive. Compression, encryption, typed dataset metadata, schema versions, and external references require a defined extension or new revision. A portable archive contains every referenced block.

All unsigned integers are fixed-width little-endian. Byte offsets are absolute from byte zero. There is no implicit padding or alignment. Ranges are half-open. File layout is header, contiguous blocks in logical order, manifest, footer.

## Header and footer

| Header offset | Size | Field |
| --- | --- | --- |
| 0 | 8 | Magic hex `4b 46 44 42 0d 0a 1a 0a` |
| 8 | 2 | Container revision, 1 |
| 10 | 2 | Codec ID |
| 12 | 2 | Codec revision |
| 14 | 2 | Feature flags, zero |
| 16 | 8 | Original payload bytes |
| 24 | 4 | Target chunk bytes, power of two, 64 KiB through 16 MiB |
| 28 | 4 | Chunk count, at most 1,048,576 |
| 32 | 8 | Reserved zero |

The final 56 bytes contain the 8-byte ASCII marker `KFDBEND!`, u64 manifest offset, u64 manifest length, then a 32-byte BLAKE3 digest of header bytes followed by manifest bytes. This detects accidental damage. Authentication for hostile inputs requires a future authenticated format profile. The footer must follow the manifest immediately. Bytes appended after a complete footer invalidate the file.

## Manifest entries

Exactly 64 bytes per entry. Position in the manifest independently identifies the logical chunk, and the stored ordinal must match its position.

| Entry offset | Size | Field |
| --- | --- | --- |
| 0 | 8 | Original payload offset |
| 8 | 8 | Encoded block offset |
| 16 | 4 | Original bytes |
| 20 | 4 | Transformed bytes, equal to original bytes here |
| 24 | 4 | Encoded bytes |
| 28 | 4 | Zero-based ordinal |
| 32 | 32 | BLAKE3 digest of verified original chunk bytes |

Payload offsets begin at zero and are contiguous. Block offsets begin at 40 and are contiguous through the manifest start. Every nonfinal chunk has exactly the header target size. A final chunk is 1 to target bytes. The chunk count equals the checked ceiling of total bytes divided by target bytes. Empty archives use zero entries, place the empty manifest at offset 40, and still carry a footer. Reject encoded blocks above `4 + 514 * (2 * transformed_bytes)` for this codec. A new game consumes at least one bit and normally four, with at most one partial rank across the whole chunk. Therefore a byte-aligned chunk has at most two games per byte. Also enforce independent operational encoded-size and work limits before allocation.

Verify header, versions, flags, count, file bounds and footer digest before trusting addressing metadata. Stream manifest validation with checked arithmetic. Reject gaps, overlapping or out-of-order blocks, repeated ordinals, missing blocks, length inconsistencies, excessive decoded or encoded size, malformed frames, trailing bytes, and digest mismatches. Content can repeat at different ordinals. Enforce an actual end-of-file check and fail closed on unknown required flags, nonzero reserved bytes or undeclared revisions. A reader never guesses a version. A migration decodes a verified old revision and writes a new archive atomically, preserving the original until validation succeeds.

A future profile must specify algorithm identifiers, encrypted and compressed byte lengths, key references, nonce strategy, authenticated manifest fields, and output limits. Database exports additionally require an explicit archive kind and canonical schema/version representation. Keep identities and metadata needed to authenticate and reconstruct every archive in the export. Never embed decryption keys.

## PGN interchange

Phase 1 validation must precede claiming PGN compatibility. Export normalized move sequences as mainline SAN with standard setup, seven roster tags, and a matching result. Use an unfinished result at codec cutoffs. A sidecar maps game order to chunks and contains codec revision, exact transformed/original lengths, integrity metadata, and archive identity. For encrypted exports, carry algorithm identifiers, nonces, key references, and authentication metadata in the sidecar. Keys travel separately. External edits or reorderings must fail archive verification.

Import is a separate bounded parser. The proposed deterministic profile accepts the standard start and one mainline per game, checks legality and canonical ranks, verifies the result against termination policy, and rejects missing or unexpected games. Unsupported variations and ambiguous sidecars fail as archive errors. General PGN parsing and arbitrary PGN-to-payload recovery are outside the initial scope.

References: [codec](chess-codec.md), [storage](../architecture/system.md), [security](../security/threat-model.md).

## Revision 2

[Revision 2](container-v2.md) separately versions compressed and authenticated encrypted profiles. Existing revision 1 readers and writers retain their original contract.
