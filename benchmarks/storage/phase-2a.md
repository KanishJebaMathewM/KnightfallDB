# Phase 2A archive baseline

## Machine and build

- Windows 10 Pro 10.0.19045, 64-bit
- Intel Core i3-5005U, 4 logical processors
- Rust 1.100.1 GNU
- Release build
- Target chunk size: 256 KiB

## 10 MiB workload

The payload contained deterministic repeated zero bytes. This workload is compressible and does
not represent high-entropy storage behavior.

| Operation | Result |
| --- | ---: |
| Source payload | 10,485,760 bytes |
| Archive | 45,086,896 bytes |
| Storage amplification | 4.299x |
| Chunks | 40 |
| End-to-end encode | 19.103 seconds |
| Full verification | 21.985 seconds |
| End-to-end decode | 20.599 seconds |
| Source/recovered SHA-256 | `E5B844CC57F57094EA4585E235F36C78C1CD222262BB89D53C94DCB4D6B3E55D` |

The timing is a single local run. It combines codec processing and local filesystem I/O. It does
not claim repeated-measurement confidence or a cross-platform result. A complete benchmark suite
should add high-entropy and representative file datasets, 64 KiB/256 KiB/1 MiB chunk comparisons,
peak memory, codec-only timing and random chunk access latency.
