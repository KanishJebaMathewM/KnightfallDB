# Codec resource and validity review

The codec accepts hostile bytes at the frame boundary. Validation occurs in two stages. Structure verifies field widths, bytes available for declared games and moves, reserved bits, promotion fields, and complete framing. Semantic replay checks legal rank, terminal outcomes, zero padding, and exact recovery. Successful replay establishes reversibility for the supplied context. Corruption detection and authentication are separate archive properties. Confidentiality requires encryption outside this codec.

| Boundary | Controls |
| --- | --- |
| `parse_frame` and `decode_binary` | Validate frame length and external context first. Reject impossible minimum game sizes before reserving parsed games. Check word availability, aggregate budgets and full consumption before replay; direct decode walks borrowed words and allocates no normalized-move collection. |
| `decode_chunk` and `serialize_frame` | Treat public chunk fields as untrusted. Recompute totals, check output and replay work, and bound recovery using known plies before allocating the output. Serializer performs replay before writing. |
| `encode_chunk` and `encode_binary` | Check input budget and track generated games and plies. Direct encode writes each completed game to a bounded frame buffer and tracks total decode work while framing. A failure drops private intermediate state. |
| Move words | Use fixed shifts and masks, checked slice access, and typed errors for reserved bits and promotion IDs. Exhaustive tests cover all 65,536 words. |
| Game workspace | One game, one legal-move buffer, and at most 257 position identities. Retain exact equality and original termination precedence. |
| File CLI | Bound input reads, require explicit expected length, and create new output files after successful codec validation. Interrupted writes can leave an incomplete new file. |

The frame path uses checked counts, conversions and byte arithmetic on native word sizes. Operational caps apply to theoretical format fields and remain independent of draft identity. The logical representation budget excludes allocator metadata, tree and vector spare capacity, the borrowed input, and other process memory. Callers admitting concurrent work need separate process-wide limits. The public APIs expose typed limit, structure and semantic errors. Failures return no recovered prefix.

Review and fuzzing evidence applies to the tested code, toolchains and inputs. Known gaps include authentication, future outer metadata validation, platform-specific performance, and prolonged fuzzing. The repository forbids unsafe application Rust. LibFuzzer and its sanitizer are development tools isolated from the shipped workspace. [Wire validation](../specifications/game-framing.md) · [Fuzzing](../../fuzz/README.md)
