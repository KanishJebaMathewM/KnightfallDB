# Phase 1C codec benchmarks

These are single-run release measurements of the Phase 1C implementation in this change, based on `233d67a`. The host used an Intel Core i3-5005U at 2.00 GHz, Windows 10 build 19045.6466, and Rust 1.100.1 (`x86_64-pc-windows-gnu`, LLVM 23.1.5). Other verification ran on the host during this sample, so small timings and throughput variation should be interpreted accordingly.

```sh
cargo run --locked --release -p knightfall-codec --example round_trip -- --benchmark
```

The example tests repeated zero bytes and pseudorandom bytes from the low byte of xorshift32, reset to seed `0x4b463143` for each size. It times encoding and decoding separately and checks byte-for-byte equality outside those intervals. The rates divide the original payload bytes or total plies by elapsed time. All ten round trips passed.

| Dataset | Input bytes | Games | Plies | Bits/ply | Bytes/game | Move elements (B) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Zeros | 100 | 4 | 211 | 3.791 | 25.00 | 633 |
| Xorshift32 | 100 | 1 | 200 | 4.000 | 100.00 | 600 |
| Zeros | 1,024 | 37 | 2,165 | 3.784 | 27.68 | 6,495 |
| Xorshift32 | 1,024 | 9 | 1,989 | 4.119 | 113.78 | 5,967 |
| Zeros | 10,240 | 361 | 21,652 | 3.783 | 28.37 | 64,956 |
| Xorshift32 | 10,240 | 87 | 20,145 | 4.067 | 117.70 | 60,435 |
| Zeros | 102,400 | 3,609 | 216,528 | 3.783 | 28.37 | 649,584 |
| Xorshift32 | 102,400 | 857 | 202,819 | 4.039 | 119.49 | 608,457 |
| Zeros | 1,048,576 | 36,955 | 2,217,253 | 3.783 | 28.37 | 6,651,759 |
| Xorshift32 | 1,048,576 | 8,717 | 2,073,804 | 4.045 | 120.29 | 6,221,412 |

| Dataset | Input bytes | Encode ms | Decode ms | Encode B/s | Decode B/s | Encode plies/s | Decode plies/s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Zeros | 100 | 2.575 | 1.678 | 38,842 | 59,581 | 81,958 | 125,715 |
| Xorshift32 | 100 | 3.955 | 1.504 | 25,283 | 66,489 | 50,565 | 132,979 |
| Zeros | 1,024 | 13.412 | 43.146 | 76,351 | 23,733 | 161,425 | 50,178 |
| Xorshift32 | 1,024 | 46.782 | 135.066 | 21,889 | 7,581 | 42,516 | 14,726 |
| Zeros | 10,240 | 520.977 | 206.334 | 19,655 | 49,628 | 41,560 | 104,936 |
| Xorshift32 | 10,240 | 430.296 | 300.769 | 23,798 | 34,046 | 46,817 | 66,978 |
| Zeros | 102,400 | 2,225.139 | 2,342.309 | 46,020 | 43,718 | 97,310 | 92,442 |
| Xorshift32 | 102,400 | 1,814.142 | 1,416.872 | 56,445 | 72,272 | 111,799 | 143,146 |
| Zeros | 1,048,576 | 19,205.937 | 19,563.936 | 54,596 | 53,597 | 115,446 | 113,334 |
| Xorshift32 | 1,048,576 | 30,013.842 | 18,954.908 | 34,936 | 55,319 | 69,095 | 109,407 |

Move-element estimates count three bytes per normalized move in this Rust build. Vector headers, spare capacity, replay state and whole-process memory are outside that estimate. See the [Phase 1D binary frame measurements](binary-framing.md) for actual serialized size and elapsed times.

[Phase 1E benchmark and capacity study](hardening.md) ? [Benchmark methodology](../../docs/benchmarks/methodology.md) · [Codec specification](../../docs/specifications/chess-codec.md)

[Phase 2B archive profile benchmarks](archive-profiles.md)
