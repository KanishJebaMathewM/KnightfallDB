# ADR 19 · Secure archive profiles

Status — Draft implementation.

Keep revision 1 for existing raw archives. Revision 2 explicitly binds lengths, algorithm IDs, archive identity and chunk order. Choose RustCrypto XChaCha20-Poly1305 for native software portability and the extended nonce. AES-256-GCM remains an alternative for future hardware-accelerated profiles and would need an independent identifier and nonce policy. Use BLAKE3's established key derivation and keyed hash with separate contexts, and OS randomness through getrandom. Zeroize local key material and temporary recovered buffers where owned by the format layer. Arbitrary process memory may still contain library, allocator and OS copies. [RustCrypto documentation](https://docs.rs/chacha20poly1305/0.10.1/chacha20poly1305/) · [BLAKE3 key derivation](https://docs.rs/blake3/latest/blake3/fn.derive_key.html)

Use Zstandard level 3 by default with an explicit decoder window and original byte limit. Level 1–9 supports a CPU/size trade-off. The current C-backed implementation builds for the supported native platforms and retains a portable standard frame. A second LZ4 profile is deferred until workload measurements justify a faster alternative. Auto avoids expanding high-entropy or already compressed chunks when the reduction is under 16 bytes. [Zstandard decoder API](https://docs.rs/zstd/0.13.3/zstd/stream/read/struct.Decoder.html)

Support local random key files. Defer passwords, KDF parameter negotiation and managed key services. Preserve Phase 1 game fixtures and keep both archive revisions draft. [Revision 2 wire specification](../specifications/container-v2.md)
