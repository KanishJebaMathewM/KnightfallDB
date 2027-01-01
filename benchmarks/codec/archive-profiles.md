# Phase 2B archive profile benchmarks

The release run used an Intel Core i3-5005U, Windows 10 x64, the Windows GNU linker and Rust 1.100.1. Its implementation uses Zstandard 0.13.6 with native Zstandard 1.6.0, RustCrypto XChaCha20-Poly1305 0.10.1, and 256 KiB original chunks. All decoded files were checked for byte equality with their source. Ciphertext and its resulting chess frame size vary between encryptions.

```sh
cargo run --release --locked -p knightfall-format --example profile_benchmark
cargo test -p knightfall-format --release --locked profile_stage_benchmark -- --ignored --nocapture
```

The archive benchmark uses zero bytes, text, JSON Lines, CSV, repeated records, seeded xorshift32, and the byte prefix of Zstandard-compressed xorshift32 data. It reports medians for three runs through 256 KiB and one run at 1 MiB and 10 MiB. The file API timings include I/O and output file synchronization. The timings were recorded on a shared test machine and show variability.

At 10 MiB, the raw profile returned the same 45,086,896-byte archive size as the historical Phase 2A run. The older 19.103-second encode and 20.599-second decode were single measurements with different system load. The new compressed results demonstrate reduced chess work on highly repetitive data. Forced Zstandard increased the 1 MiB high-entropy compressed length by 60 bytes before chess encoding. Auto keeps that input raw. Storage figures reflect representation cost and ordinary data compression.

## Observed archive and transform sizes

| Input | Bytes | Profile | After compression (B) | Tag overhead (B) | Chess frames (B) | Archive (B) | Amplification | Size change vs raw |
| --- | ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| zeros | 1,024 | raw | 1024 | 0 | 4408 | 4,568 | 4.460938x | +0.000% |
| zeros | 1,024 | zstd | 19 | 0 | 76 | 276 | 0.269531x | -93.958% |
| zeros | 1,024 | encrypted | 1024 | 16 | 4074 | 4,274 | 4.173828x | -6.436% |
| zeros | 1,024 | zstd+encrypted | 19 | 16 | 132 | 332 | 0.324219x | -92.732% |
| text | 1,024 | raw | 1024 | 0 | 4120 | 4,280 | 4.179688x | +0.000% |
| text | 1,024 | zstd | 66 | 0 | 250 | 450 | 0.439453x | -89.486% |
| text | 1,024 | encrypted | 1024 | 16 | 4130 | 4,330 | 4.228516x | +1.168% |
| text | 1,024 | zstd+encrypted | 66 | 16 | 296 | 496 | 0.484375x | -88.411% |
| json | 1,024 | raw | 1024 | 0 | 4064 | 4,224 | 4.125000x | +0.000% |
| json | 1,024 | zstd | 65 | 0 | 250 | 450 | 0.439453x | -89.347% |
| json | 1,024 | encrypted | 1024 | 16 | 4092 | 4,292 | 4.191406x | +1.610% |
| json | 1,024 | zstd+encrypted | 65 | 16 | 320 | 520 | 0.507812x | -87.689% |
| csv | 1,024 | raw | 1024 | 0 | 4050 | 4,210 | 4.111328x | +0.000% |
| csv | 1,024 | zstd | 44 | 0 | 166 | 366 | 0.357422x | -91.306% |
| csv | 1,024 | encrypted | 1024 | 16 | 4154 | 4,354 | 4.251953x | +3.420% |
| csv | 1,024 | zstd+encrypted | 44 | 16 | 228 | 428 | 0.417969x | -89.834% |
| records | 1,024 | raw | 1024 | 0 | 4146 | 4,306 | 4.205078x | +0.000% |
| records | 1,024 | zstd | 41 | 0 | 148 | 348 | 0.339844x | -91.918% |
| records | 1,024 | encrypted | 1024 | 16 | 4036 | 4,236 | 4.136719x | -1.626% |
| records | 1,024 | zstd+encrypted | 41 | 16 | 204 | 404 | 0.394531x | -90.618% |
| entropy | 1,024 | raw | 1024 | 0 | 4042 | 4,202 | 4.103516x | +0.000% |
| entropy | 1,024 | zstd | 1034 | 0 | 4160 | 4,360 | 4.257812x | +3.760% |
| entropy | 1,024 | encrypted | 1024 | 16 | 4070 | 4,270 | 4.169922x | +1.618% |
| entropy | 1,024 | zstd+encrypted | 1034 | 16 | 4122 | 4,322 | 4.220703x | +2.856% |
| compressed | 1,024 | raw | 1024 | 0 | 4126 | 4,286 | 4.185547x | +0.000% |
| compressed | 1,024 | zstd | 1034 | 0 | 3970 | 4,170 | 4.072266x | -2.706% |
| compressed | 1,024 | encrypted | 1024 | 16 | 4172 | 4,372 | 4.269531x | +2.007% |
| compressed | 1,024 | zstd+encrypted | 1034 | 16 | 4168 | 4,368 | 4.265625x | +1.913% |
| entropy | 65,536 | raw | 65536 | 0 | 260012 | 260,172 | 3.969910x | +0.000% |
| entropy | 65,536 | zstd | 65546 | 0 | 259836 | 260,036 | 3.967834x | -0.052% |
| entropy | 65,536 | encrypted | 65536 | 16 | 260036 | 260,236 | 3.970886x | +0.025% |
| entropy | 65,536 | zstd+encrypted | 65546 | 16 | 259912 | 260,112 | 3.968994x | -0.023% |
| records | 262,144 | raw | 262144 | 0 | 1086006 | 1,086,166 | 4.143394x | +0.000% |
| records | 262,144 | zstd | 56 | 0 | 198 | 398 | 0.001518x | -99.963% |
| records | 262,144 | encrypted | 262144 | 16 | 1040590 | 1,040,790 | 3.970299x | -4.178% |
| records | 262,144 | zstd+encrypted | 56 | 16 | 282 | 482 | 0.001839x | -99.956% |
| zeros | 1,048,576 | raw | 1048576 | 0 | 4508424 | 4,508,776 | 4.299904x | +0.000% |
| zeros | 1,048,576 | zstd | 104 | 0 | 384 | 800 | 0.000763x | -99.982% |
| zeros | 1,048,576 | encrypted | 1048576 | 64 | 4158930 | 4,159,346 | 3.966661x | -7.750% |
| zeros | 1,048,576 | zstd+encrypted | 104 | 64 | 638 | 1,054 | 0.001005x | -99.977% |
| entropy | 1,048,576 | raw | 1048576 | 0 | 4162450 | 4,162,802 | 3.969957x | +0.000% |
| entropy | 1,048,576 | zstd | 1048636 | 0 | 4164714 | 4,165,130 | 3.972178x | +0.056% |
| entropy | 1,048,576 | encrypted | 1048576 | 64 | 4163960 | 4,164,376 | 3.971458x | +0.038% |
| entropy | 1,048,576 | zstd+encrypted | 1048636 | 64 | 4162468 | 4,162,884 | 3.970036x | +0.002% |
| zeros | 10,485,760 | raw | 10485760 | 0 | 45084240 | 45,086,896 | 4.299821x | +0.000% |
| zeros | 10,485,760 | zstd | 1040 | 0 | 3840 | 6,848 | 0.000653x | -99.985% |
| zeros | 10,485,760 | encrypted | 10485760 | 640 | 41649598 | 41,652,606 | 3.972302x | -7.617% |
| zeros | 10,485,760 | zstd+encrypted | 1040 | 640 | 6384 | 9,392 | 0.000896x | -99.979% |

## Wall-clock pipeline timings

Throughput is original payload kilobytes per second, in decimal units. Verification performs complete recovery to a sink.

| Input | Bytes | Profile | Encode ms | Verify ms | Decode ms | Encode kB/s | Decode kB/s |
| --- | ---: | --- | ---: | ---: | ---: | ---: | ---: |
| zeros | 1,024 | raw | 19.978 | 5.779 | 12.508 | 51.3 | 81.9 |
| zeros | 1,024 | zstd | 14.145 | 0.423 | 10.213 | 72.4 | 100.3 |
| zeros | 1,024 | encrypted | 18.562 | 4.847 | 15.761 | 55.2 | 65.0 |
| zeros | 1,024 | zstd+encrypted | 12.067 | 0.522 | 9.851 | 84.9 | 103.9 |
| text | 1,024 | raw | 15.775 | 7.252 | 14.182 | 64.9 | 72.2 |
| text | 1,024 | zstd | 15.621 | 0.683 | 12.542 | 65.6 | 81.6 |
| text | 1,024 | encrypted | 14.631 | 5.215 | 14.863 | 70.0 | 68.9 |
| text | 1,024 | zstd+encrypted | 16.019 | 0.727 | 13.340 | 63.9 | 76.8 |
| json | 1,024 | raw | 17.783 | 7.298 | 15.935 | 57.6 | 64.3 |
| json | 1,024 | zstd | 16.618 | 0.697 | 11.398 | 61.6 | 89.8 |
| json | 1,024 | encrypted | 15.669 | 4.488 | 15.706 | 65.4 | 65.2 |
| json | 1,024 | zstd+encrypted | 17.062 | 1.505 | 13.299 | 60.0 | 77.0 |
| csv | 1,024 | raw | 15.047 | 6.578 | 15.196 | 68.1 | 67.4 |
| csv | 1,024 | zstd | 15.018 | 0.536 | 10.518 | 68.2 | 97.4 |
| csv | 1,024 | encrypted | 16.183 | 4.477 | 14.198 | 63.3 | 72.1 |
| csv | 1,024 | zstd+encrypted | 14.121 | 0.690 | 11.975 | 72.5 | 85.5 |
| records | 1,024 | raw | 20.659 | 6.409 | 16.709 | 49.6 | 61.3 |
| records | 1,024 | zstd | 19.508 | 0.572 | 14.341 | 52.5 | 71.4 |
| records | 1,024 | encrypted | 15.818 | 4.264 | 17.777 | 64.7 | 57.6 |
| records | 1,024 | zstd+encrypted | 14.065 | 0.624 | 12.702 | 72.8 | 80.6 |
| entropy | 1,024 | raw | 19.804 | 7.719 | 16.318 | 51.7 | 62.8 |
| entropy | 1,024 | zstd | 18.981 | 4.265 | 15.226 | 53.9 | 67.3 |
| entropy | 1,024 | encrypted | 15.101 | 4.712 | 15.168 | 67.8 | 67.5 |
| entropy | 1,024 | zstd+encrypted | 15.575 | 6.144 | 15.099 | 65.7 | 67.8 |
| compressed | 1,024 | raw | 14.145 | 6.766 | 15.696 | 72.4 | 65.2 |
| compressed | 1,024 | zstd | 16.012 | 4.275 | 15.593 | 64.0 | 65.7 |
| compressed | 1,024 | encrypted | 16.314 | 4.334 | 14.869 | 62.8 | 68.9 |
| compressed | 1,024 | zstd+encrypted | 14.824 | 4.516 | 14.765 | 69.1 | 69.4 |
| entropy | 65,536 | raw | 616.143 | 579.407 | 573.421 | 106.4 | 114.3 |
| entropy | 65,536 | zstd | 391.201 | 540.967 | 418.108 | 167.5 | 156.7 |
| entropy | 65,536 | encrypted | 427.427 | 372.453 | 436.818 | 153.3 | 150.0 |
| entropy | 65,536 | zstd+encrypted | 393.643 | 432.546 | 451.731 | 166.5 | 145.1 |
| records | 262,144 | raw | 1562.601 | 1647.723 | 1520.228 | 167.8 | 172.4 |
| records | 262,144 | zstd | 33.524 | 1.737 | 19.250 | 7,819.6 | 13,617.9 |
| records | 262,144 | encrypted | 1615.191 | 1751.027 | 1839.847 | 162.3 | 142.5 |
| records | 262,144 | zstd+encrypted | 16.912 | 1.792 | 13.750 | 15,500.5 | 19,065.0 |
| zeros | 1,048,576 | raw | 5684.063 | 6901.646 | 6425.166 | 184.5 | 163.2 |
| zeros | 1,048,576 | zstd | 18.164 | 4.918 | 19.405 | 57,728.3 | 54,036.4 |
| zeros | 1,048,576 | encrypted | 5457.329 | 6392.585 | 4508.651 | 192.1 | 232.6 |
| zeros | 1,048,576 | zstd+encrypted | 17.375 | 5.244 | 20.052 | 60,349.7 | 52,292.8 |
| entropy | 1,048,576 | raw | 4696.531 | 6890.065 | 4731.803 | 223.3 | 221.6 |
| entropy | 1,048,576 | zstd | 8171.493 | 6208.702 | 7154.583 | 128.3 | 146.6 |
| entropy | 1,048,576 | encrypted | 6092.589 | 5373.496 | 9285.925 | 172.1 | 112.9 |
| entropy | 1,048,576 | zstd+encrypted | 12829.960 | 6424.216 | 6716.923 | 81.7 | 156.1 |
| zeros | 10,485,760 | raw | 61200.813 | 48109.905 | 47992.232 | 171.3 | 218.5 |
| zeros | 10,485,760 | zstd | 79.250 | 48.847 | 102.764 | 132,312.4 | 102,037.3 |
| zeros | 10,485,760 | encrypted | 49288.630 | 43184.492 | 49644.082 | 212.7 | 211.2 |
| zeros | 10,485,760 | zstd+encrypted | 73.945 | 42.297 | 86.112 | 141,804.9 | 121,768.9 |

## Transform stages

The isolated stage benchmark uses 256 KiB of repeated records, in memory, with medians of three runs. The preparation column includes copying for the two raw paths. This experiment excludes file I/O, manifest work and publication.

| Profile | Prepare or compress (ms) | AEAD seal (ms) | Chess encode (ms) | Chess decode (ms) |
| --- | ---: | ---: | ---: | ---: |
| raw | 0.058 | 0.000 | 978.323 | 1309.056 |
| zstd | 0.829 | 0.000 | 0.271 | 0.218 |
| encrypted | 0.293 | 0.945 | 1174.088 | 1138.943 |
| combined | 0.433 | 0.008 | 0.477 | 0.341 |

## Working set

Separate CLI processes encoded and decoded a 1 MiB zero file. PowerShell polled the Windows process peak working set every 10 ms. These figures are sampled whole-process observations in bytes. The very short compressed operations can finish between polls, so their values are lower-confidence observations.

| Profile | Encode peak observed (B) | Decode peak observed (B) |
| --- | ---: | ---: |
| Raw | 5,472,256 | 5,447,680 |
| Zstandard | 5,332,992 | 2,084,864 |
| Encryption | 7,495,680 | 7,450,624 |
| Zstandard and encryption | 2,084,864 | 5,320,704 |

[Profile specification](../../docs/specifications/container-v2.md) · [Codec baseline](hardening.md)
