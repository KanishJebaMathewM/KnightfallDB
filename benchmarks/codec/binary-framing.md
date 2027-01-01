# Phase 1D binary frame benchmark

Single-run release measurements of Phase 1D based on merged Phase 1C commit `88e7483`. The host used an Intel Core i3-5005U at 2.00 GHz, Windows 10 build 19045.6466, and Rust 1.100.1 for `x86_64-pc-windows-gnu` (LLVM 23.1.5). Other verification tasks shared the machine. Timings are preliminary.

```sh
cargo run --release --locked -p knightfall-codec --example frame_benchmark
```

Each input was either all zero bytes or the low bytes of xorshift32 seeded with `0x4b46_3143`, reset for each size. Every row passed byte-exact payload recovery, equality of both serialization paths, equality of parsed moves, and the formula `4 + 2G + 2M`. The empty payload produced four bytes. Amplification is undefined for empty input.

| Dataset | Input bytes | Frame bytes | Games | Plies | Framing bytes | Bits/ply | Payload bytes/game | Amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| zeros | 1 | 10 | 1 | 2 | 6 | 4.000 | 1.000 | 10.000× |
| xorshift32 | 1 | 10 | 1 | 2 | 6 | 4.000 | 1.000 | 10.000× |
| zeros | 100 | 434 | 4 | 211 | 12 | 3.791 | 25.000 | 4.340× |
| xorshift32 | 100 | 406 | 1 | 200 | 6 | 4.000 | 100.000 | 4.060× |
| zeros | 1024 | 4408 | 37 | 2165 | 78 | 3.784 | 27.676 | 4.305× |
| xorshift32 | 1024 | 4000 | 9 | 1989 | 22 | 4.119 | 113.778 | 3.906× |
| zeros | 10240 | 44030 | 361 | 21652 | 726 | 3.783 | 28.366 | 4.300× |
| xorshift32 | 10240 | 40468 | 87 | 20145 | 178 | 4.067 | 117.701 | 3.952× |
| zeros | 102400 | 440278 | 3609 | 216528 | 7222 | 3.783 | 28.374 | 4.300× |
| xorshift32 | 102400 | 407356 | 857 | 202819 | 1718 | 4.039 | 119.487 | 3.978× |
| zeros | 1048576 | 4508420 | 36955 | 2217253 | 73914 | 3.783 | 28.374 | 4.300× |
| xorshift32 | 1048576 | 4165046 | 8717 | 2073804 | 17438 | 4.045 | 120.291 | 3.972× |

| Dataset | Input bytes | Encode ms | Serialize ms | Parse ms | Decode ms | Direct round trip ms | Direct B/s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| zeros | 1 | 0.443 | 0.019 | 0.025 | 0.044 | 0.025 | 40323 |
| xorshift32 | 1 | 0.040 | 0.020 | 0.023 | 0.015 | 0.029 | 34130 |
| zeros | 100 | 2.468 | 1.299 | 1.747 | 1.659 | 1.537 | 65070 |
| xorshift32 | 100 | 4.878 | 1.308 | 1.091 | 0.754 | 1.542 | 64847 |
| zeros | 1024 | 7.883 | 9.448 | 7.261 | 8.565 | 15.984 | 64062 |
| xorshift32 | 1024 | 14.071 | 7.138 | 8.420 | 7.444 | 15.418 | 66417 |
| zeros | 10240 | 74.183 | 85.719 | 52.491 | 54.673 | 116.439 | 87943 |
| xorshift32 | 10240 | 95.264 | 81.656 | 75.806 | 91.384 | 148.212 | 69090 |
| zeros | 102400 | 531.497 | 658.281 | 553.585 | 573.272 | 1193.281 | 85814 |
| xorshift32 | 102400 | 834.805 | 961.363 | 794.719 | 728.405 | 1574.148 | 65051 |
| zeros | 1048576 | 5816.361 | 5899.561 | 5941.682 | 8424.142 | 16904.020 | 62031 |
| xorshift32 | 1048576 | 8527.006 | 7919.241 | 9825.357 | 18266.166 | 28257.102 | 37108 |

Framing bytes count the frame header and game headers. Encode and decode columns time the in-memory API. Parse and serialize columns time the validating public APIs, including one replay each. The direct round trip independently times `encode_binary` and `decode_binary` together. It avoids duplicate validation within the direct encode/decode workflow, so its duration need not equal the sum of the four diagnostic columns. All B/s figures use original payload bytes. Peak memory was outside this measurement.

Phase 1E can profile replay and allocations before comparing more compact rank packing, mixed-radix coding, or alternative frame layouts. Incremental parsing, direct streaming serialization, memory mapping, parallel chunks and compression are separate design opportunities. Any change to canonical bytes requires a documented compatibility decision. [Phase 1C baseline](README.md) · [Wire specification](../../docs/specifications/game-framing.md)
