# Phase 1E performance and capacity

The benchmark compares draft codec 1/1 against the merged Phase 1D baseline, `f2e947c`. See [Phase 1C](README.md) for the in-memory single-run baseline and [Phase 1D](binary-framing.md) for the first portable-frame measurements. Those older runs used different timing intervals and are recorded separately.

```sh
cargo run --locked --release -p knightfall-codec --example hardening_benchmark -- probe
cargo run --locked --release -p knightfall-codec --example hardening_benchmark -- quick
cargo run --locked --release -p knightfall-codec --example hardening_benchmark -- full
cargo run --locked --release -p knightfall-codec --example hardening_benchmark -- parallel
```

The standard-library harness records medians of three runs and asserts move-order and frame equality, byte-exact output, and equality across both API paths in every sample. It reports payload and frame byte counts, games, plies, average plies and frame bytes per game, effective bits per ply, amplification, and six elapsed stages. Dividing payload bytes by the stage duration gives payload throughput. The reported direct round-trip duration is the sum of the direct encode and decode medians.

Use 100 bytes, 1 KiB and 10 KiB across zeros, repeated patterns, text, JSON Lines, CSV and deterministic high-entropy synthetic bytes. The full run adds 64 KiB, 256 KiB and 1 MiB for zeros and high-entropy data. Timing small working sets is sensitive to initialization, scheduling and clock noise. The `probe` instrumented pass separates canonical legal move generation and validated application/adjudication on recorded 64 KiB game histories. Rank arithmetic and codec bookkeeping are outside those timed intervals. No native sample profiler is needed to reproduce the instrumentation.

## Why these changes

The baseline probe spent most of its sampled time on canonical move generation and ordering. The adapter now groups legal destination squares by numeric origin and traverses both dimensions in ascending order. Promotions within each destination retain their specified identifier order. Overlapping canonical destinations are still rejected. The game and move-list allocations are reused across plies and game resets.

Binary encoding appends completed games directly to the output. Binary decoding checks borrowed fields before semantic replay and reads the moves from those same bytes. Both keep at most one chess game of transient move state. Public APIs that return or accept in-memory chunks retain their ownership and validation contracts. Replay's exact repetition table, legal application, rank constraints and termination precedence remain required.

## Release measurements

The host used an Intel Core i3-5005U at 2.00 GHz, Windows 10 build 19045.6466, and Rust 1.100.1 for `x86_64-pc-windows-gnu`. This run used the Phase 1E implementation commit `5ffa4c3` and medians of three samples per workload. Small samples and the shared test environment can increase variance.

| Dataset | Payload B | Frame B | Games | Plies | Plies/game | Bits/ply | Frame B/game | Amplification |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| zeros | 100 | 434 | 4 | 211 | 52.750 | 3.791 | 108.500 | 4.340? |
| pattern | 100 | 394 | 1 | 194 | 194.000 | 4.124 | 394.000 | 3.940? |
| text | 100 | 372 | 2 | 182 | 91.000 | 4.396 | 186.000 | 3.720? |
| json | 100 | 392 | 1 | 193 | 193.000 | 4.145 | 392.000 | 3.920? |
| csv | 100 | 418 | 1 | 206 | 206.000 | 3.883 | 418.000 | 4.180? |
| entropy | 100 | 406 | 1 | 200 | 200.000 | 4.000 | 406.000 | 4.060? |
| zeros | 1024 | 4408 | 37 | 2165 | 58.514 | 3.784 | 119.135 | 4.305? |
| pattern | 1024 | 4352 | 9 | 2165 | 240.556 | 3.784 | 483.556 | 4.250? |
| text | 1024 | 4064 | 9 | 2021 | 224.556 | 4.053 | 451.556 | 3.969? |
| json | 1024 | 3994 | 9 | 1986 | 220.667 | 4.125 | 443.778 | 3.900? |
| csv | 1024 | 4130 | 9 | 2054 | 228.222 | 3.988 | 458.889 | 4.033? |
| entropy | 1024 | 4000 | 9 | 1989 | 221.000 | 4.119 | 444.444 | 3.906? |
| zeros | 10240 | 44030 | 361 | 21652 | 59.978 | 3.783 | 121.967 | 4.300? |
| pattern | 10240 | 43836 | 86 | 21830 | 253.837 | 3.753 | 509.721 | 4.281? |
| text | 10240 | 40358 | 86 | 20091 | 233.616 | 4.077 | 469.279 | 3.941? |
| json | 10240 | 40448 | 83 | 20139 | 242.639 | 4.068 | 487.325 | 3.950? |
| csv | 10240 | 40562 | 85 | 20194 | 237.576 | 4.057 | 477.200 | 3.961? |
| entropy | 10240 | 40468 | 87 | 20145 | 231.552 | 4.067 | 465.149 | 3.952? |
| zeros | 65536 | 281778 | 2310 | 138577 | 59.990 | 3.783 | 121.982 | 4.300? |
| entropy | 65536 | 260350 | 547 | 129626 | 236.976 | 4.045 | 475.960 | 3.973? |
| zeros | 262144 | 1127106 | 9239 | 554312 | 59.997 | 3.783 | 121.994 | 4.300? |
| entropy | 262144 | 1042770 | 2181 | 519202 | 238.057 | 4.039 | 478.116 | 3.978? |
| zeros | 1048576 | 4508420 | 36955 | 2217253 | 59.999 | 3.783 | 121.998 | 4.300? |
| entropy | 1048576 | 4165046 | 8717 | 2073804 | 237.903 | 4.045 | 477.807 | 3.972? |

| Dataset | Payload B | Encode ms | Serialize ms | Parse ms | Decode ms | Direct encode ms | Direct decode ms | Direct round trip B/s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| zeros | 100 | 0.364 | 0.340 | 0.326 | 0.374 | 0.296 | 0.335 | 158,479 |
| pattern | 100 | 0.422 | 0.370 | 0.345 | 0.357 | 0.340 | 0.381 | 138,696 |
| text | 100 | 0.372 | 0.434 | 0.381 | 0.367 | 0.511 | 0.562 | 93,197 |
| json | 100 | 0.387 | 0.712 | 0.653 | 0.637 | 0.438 | 0.632 | 93,371 |
| csv | 100 | 0.908 | 0.624 | 0.892 | 0.425 | 0.404 | 0.415 | 122,100 |
| entropy | 100 | 0.538 | 0.393 | 0.519 | 0.641 | 0.616 | 0.417 | 96,805 |
| zeros | 1024 | 5.214 | 3.220 | 3.186 | 3.284 | 3.119 | 3.343 | 158,465 |
| pattern | 1024 | 7.431 | 3.595 | 3.968 | 5.054 | 3.426 | 3.976 | 138,341 |
| text | 1024 | 4.359 | 4.440 | 3.733 | 4.730 | 3.866 | 4.433 | 123,388 |
| json | 1024 | 3.639 | 3.885 | 3.884 | 4.915 | 3.585 | 3.975 | 135,450 |
| csv | 1024 | 4.116 | 3.869 | 4.228 | 3.828 | 3.587 | 4.129 | 132,711 |
| entropy | 1024 | 4.877 | 4.253 | 3.980 | 4.183 | 3.837 | 3.888 | 132,557 |
| zeros | 10240 | 33.026 | 33.115 | 32.894 | 34.799 | 32.234 | 34.758 | 152,856 |
| pattern | 10240 | 35.988 | 35.628 | 43.347 | 40.869 | 32.038 | 43.434 | 135,678 |
| text | 10240 | 39.702 | 38.965 | 36.109 | 41.447 | 36.254 | 36.978 | 139,830 |
| json | 10240 | 43.693 | 39.364 | 38.400 | 40.424 | 35.491 | 38.861 | 137,723 |
| csv | 10240 | 47.526 | 44.449 | 45.238 | 44.569 | 50.228 | 54.892 | 97,412 |
| entropy | 10240 | 36.745 | 41.228 | 39.812 | 39.699 | 35.906 | 38.204 | 138,173 |
| zeros | 65536 | 274.257 | 247.367 | 225.553 | 232.193 | 234.523 | 298.145 | 123,033 |
| entropy | 65536 | 255.270 | 274.115 | 265.792 | 253.901 | 258.927 | 265.898 | 124,872 |
| zeros | 262144 | 1161.808 | 1053.819 | 1083.303 | 1177.853 | 1103.881 | 1135.137 | 117,080 |
| entropy | 262144 | 1012.638 | 1068.662 | 1216.593 | 1405.430 | 1215.988 | 1156.372 | 110,499 |
| zeros | 1048576 | 4284.692 | 4391.911 | 4273.450 | 4359.863 | 4481.521 | 6794.358 | 92,993 |
| entropy | 1048576 | 5158.330 | 4235.557 | 4631.711 | 3347.013 | 3677.977 | 5444.555 | 114,944 |

The four individual stage columns retain their API costs, including semantic validation in public serialization and parsing. The direct encode/decode throughputs use the sum of the two direct medians, not the sum of the four diagnostic stages. At 1 MiB, Phase 1D single-run direct throughput was 62,031 B/s for zeros and 37,108 B/s for xorshift32. The Phase 1E medians were 92,993 B/s and 114,944 B/s. Those runs have differing system load and sample counts. The size ratios stayed fixed at 4.300? and 3.972?. Each ply costs two bytes on the wire and carries roughly four payload bits in these workloads, with per-game and per-frame headers contributing the rest.

### Paired 64 KiB comparison

The same benchmark harness was compiled against the Phase 1D merge in a separate build directory. The baseline and hardened probes and quick benchmarks ran sequentially on the same host. The probe isolates canonical generation and the existing validated move application and adjudication. It includes per-ply timer overhead.

| 64 KiB dataset | Canonical generation, 1D ? 1E | Validated apply and adjudication, 1D ? 1E | Direct round trip, 1D ? 1E |
| --- | ---: | ---: | ---: |
| Zeros | 348.4 ? 186.4 ms | 110.4 ? 99.1 ms | 693.082 ? 270.417 ms |
| High entropy | 399.0 ? 280.9 ms | 114.9 ? 145.1 ms | 948.926 ? 317.894 ms |

The paired direct medians were 2.56? and 2.99? as fast on those two samples. The pre-change probe attributed about 71?74% of its elapsed replay time to canonical generation. The after-change probe reduced generation time while application and adjudication varied. These comparisons do not isolate board cloning and repetition into separate timers, and machine load can move the timing results.

### Whole-process working set

Each operation ran in a separate Windows CLI process on the 1 MiB zero-filled file. PowerShell sampled Windows `PeakWorkingSet64` every 100 ms during execution. Results include program and runtime overhead and are one sample per operation.

| Operation | Phase 1D peak bytes | Phase 1E peak bytes | Change |
| --- | ---: | ---: | ---: |
| Encode block | 13,705,216 | 10,428,416 | ?23.9% |
| Decode block | 21,561,344 | 14,295,040 | ?33.7% |

Both generated frames were byte-identical, with SHA-256 `07f16697e8e34550187db49280006f47effd29ac49c2efac522dd222497b539e`, and both recovered files matched the source. The frame encoder's initial reservation hint is bounded by the configured frame cap. It changes allocations only; size remains governed by checked actual counts.

### Independent-worker experiment

The diagnostic harness ran eight 64 KiB high-entropy chunks per sample, with a fixed seed and distinct first byte per chunk. It used scoped standard-library threads capped at the host's reported maximum of four logical workers. It checked decoded bytes and reproduced the precomputed ordered frames. The medians below exclude file I/O and are specific to this workload.

| Workers | Median ms | Payload B/s | Speedup | Efficiency |
| --- | ---: | ---: | ---: | ---: |
| 1 | 2,932.173 | 178,805 | 1.000? | 100.0% |
| 2 | 1,673.353 | 313,316 | 1.752? | 87.6% |
| 4 | 1,326.185 | 395,335 | 2.211? | 55.3% |

This experiment supports independent chunk work and shows sublinear scaling on this host. The production codec stays single-threaded. [Worker design](../../docs/architecture/parallel-codec.md)

## Scale model

The following is an extrapolation from actual Phase 1D 1 MiB samples, using independent 1 MiB chunks. It excludes archive metadata, future transforms and storage I/O. The measured source was 8,717–36,955 games, 2,073,804–2,217,253 plies and 4,165,046–4,508,420 frame bytes per 1 MiB. Larger values below are arithmetic projections and were outside this benchmark.

| Input | Games | Plies | Frame size in the input's unit |
| --- | ---: | ---: | ---: |
| 1 MiB | 8,717–36,955 | 2.07–2.22 million | 3.972–4.300 MiB |
| 10 MiB | 87,170–369,550 | 20.7–22.2 million | 39.72–43.00 MiB |
| 100 MiB | 871,700–3,695,500 | 207–222 million | 397.2–430.0 MiB |
| 1 GiB | 8.93–37.84 million | 2.12–2.27 billion | 3.972–4.300 GiB |
| 10 GiB | 89.26–378.42 million | 21.24–22.70 billion | 39.72–43.00 GiB |
| 100 GiB | 0.893–3.784 billion | 212.36–227.05 billion | 397.2–430.0 GiB |

### Round-trip time projection

The timing model multiplies the Phase 1E 1 MiB direct round-trip medians (9.123?11.276 seconds) by the number of independent fixed-size chunks. A hypothetical two-fold aggregate improvement illustrates parallel potential. The table does not model contention, queue stalls, data distribution, compression, manifests, network, or bandwidth.

| Input | Sequential round trip | At hypothetical 2? aggregate throughput |
| --- | ---: | ---: |
| 1 MiB | 9.1?11.3 s | 4.6?5.6 s |
| 10 MiB | 91?113 s | 46?56 s |
| 100 MiB | 15.2?18.8 min | 7.6?9.4 min |
| 1 GiB | 2.59?3.21 h | 1.30?1.60 h |
| 10 GiB | 25.9?32.1 h | 13.0?16.0 h |
| 100 GiB | 10.8?13.4 days | 5.4?6.7 days |

The encoding represents information in move choice and increases byte storage for these samples. Chunking bounds working memory while leaving this expansion. With one bounded input, output and worst-case admitted frame, the default byte ceilings total 18 MiB per active worker before application overhead and replay state. Decoding can borrow the frame instead of copying it. A queue needs its own limits for queued inputs and frames awaiting ordered publication. [Parallel codec design](../../docs/architecture/parallel-codec.md)
