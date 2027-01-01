# Draft KFDB revision 2 profiles

[Revision 1](container.md) remains an unchanged, uncompressed archive. Revision 2 supports a clear raw profile, Zstandard, XChaCha20-Poly1305, and Zstandard followed by XChaCha20-Poly1305. In all profiles the authoritative transformed bytes are encoded as legal chess games using draft codec 1/1. The revision 2 file layout is a 72-byte header, contiguous game frames, a manifest of 72-byte entries, and a 56-byte footer. All integers are unsigned little-endian.

## Header

| Offset | Bytes | Value |
| --- | ---: | --- |
| 0 | 8 | `4b 46 44 42 0d 0a 1a 0a` |
| 8 | 2 | Container revision 2 |
| 10 | 2 | Codec ID 1 |
| 12 | 2 | Codec revision 1 |
| 14 | 2 | Flags, bit 0 for compression policy enabled and bit 1 for encryption; other bits zero |
| 16 | 8 | Original payload length |
| 24 | 4 | Target original chunk size, powers of two from 64 KiB through 1 MiB |
| 28 | 4 | Chunk count, at most 1,048,576 and equal to ceiling of payload length divided by target |
| 32 | 1 | Compression policy, 0 off, 1 forced Zstandard, 2 automatic Zstandard |
| 33 | 1 | AEAD algorithm, 0 off, 1 XChaCha20-Poly1305 |
| 34 | 1 | Compression level 1–9 when enabled, otherwise zero |
| 35 | 5 | Zero |
| 40 | 16 | Archive identity and nonce prefix, random for encrypted archives and zero otherwise |
| 56 | 16 | Key hint, first 16 bytes of keyed BLAKE3 over ASCII `KFDB2 key hint` and the identity; zero for clear archives |

The key hint uses the manifest key. It is archive-specific and may identify matching local key material, with no key registry or raw key embedded in the format. Authenticated verification uses the full manifest MAC. An empty archive still carries the header, empty manifest and footer.

## Manifest and footer

| Entry offset | Bytes | Value |
| --- | ---: | --- |
| 0 | 8 | Offset in original payload |
| 8 | 8 | Absolute offset of encoded frame |
| 16 | 4 | Original length |
| 20 | 4 | Length after compression selection |
| 24 | 4 | Final transformed length, includes 16-byte tag when encrypted |
| 28 | 4 | Encoded game frame byte length |
| 32 | 4 | Zero-based ordinal |
| 36 | 1 | Applied compression, 0 raw or 1 Zstandard |
| 37 | 3 | Zero |
| 40 | 32 | BLAKE3 digest of encoded frame bytes |

All nonfinal chunks have the target original length. The final chunk is nonempty and covers the exact remaining original bytes. The first frame starts at offset 72. Payload/encoded offsets are contiguous. The footer starts at EOF minus 56. Footer offsets 0, 8, 16 and 24 contain ASCII `KFDBEND!`, manifest absolute offset (u64), manifest byte length (u64), and the full 32-byte authenticator. The manifest ends at the footer and is exactly 72 times the chunk count. Extra bytes and unknown identifiers fail closed.

The authenticator hashes the concatenation of ASCII `KFDB2 manifest`, the full 72-byte header, the full manifest, and the first 24 footer bytes. Clear profiles use unkeyed BLAKE3 for accidental damage checks. Encrypted profiles use BLAKE3 keyed hashing with the dedicated manifest key. The authenticated per-frame digest permits rejection before chess replay. Public sizes, key hints, profiles, and frame digests remain visible.

## Transforms and authentication

In order, apply optional compression, optional encryption, then chess encoding. Zstandard writes one standard frame with at most a 1 MiB window, with no dictionary. Auto compresses once and applies the result only when compressed length plus 16 is at most original length. Both alternatives have the same fixed metadata size and tag overhead, so those fields cancel in the decision. The level is recorded and defaults to 3. Writer determinism for compressed bytes is scoped to the pinned encoder and settings. Readers enforce one standard frame, a window limit, and exact original output, and reject truncated or trailing streams.

Use a uniformly random 32-byte local key. Derive distinct 32-byte keys with the standard BLAKE3 `derive_key` API and the exact contexts `KnightfallDB v2 chunk AEAD key` and `KnightfallDB v2 manifest MAC key`. The chunk nonce is the random 16-byte archive prefix concatenated with the ordinal widened to u64 little-endian. Each write creates its own OS-random prefix and uses every ordinal once. Do not reuse an encrypted archive header to write new chunks. Keep the number of archives per key well below the random-prefix birthday bound, with a documented operational rekey ceiling of 2³² archives per key.

Chunk associated data is the complete 72-byte header followed by ordinal, original length, compressed length and transformed length as four u32 little-endian values, then a one-byte applied compression identifier. The AEAD tag follows the ciphertext before chess encoding. The AAD excludes encoded extent and frame digest to avoid a ciphertext dependency. Those fields are bound by the manifest MAC. Require authenticated metadata before keyed frame selection and authentication of recovered transformed bytes before any decompression or plaintext release.

## Limits and verification

Check archive bytes, manifest bytes, original lengths, chunk counts and transformed/encoded caps before allocating individual blocks. Default transformed cap is 1 MiB, including tag bytes, and the default frame cap is 16 MiB. A 1 MiB original chunk may fail the transform budget after compression expansion or a tag. The 256 KiB default accommodates either. Keyless inspection of an encrypted archive validates structural relationships only. Supply a trusted key file when the application expects encryption. The keyed API and CLI reject clear archives when a key is supplied. A reader cannot determine the intended profile of an unrelated file without expected context.

[CLI usage](../../crates/knightfall-cli/README.md) · [Security model](../security/threat-model.md) · [Decision](../adr/0019-secure-archive-profiles.md)
