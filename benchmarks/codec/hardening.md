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

The encoding represents information in move choice and increases byte storage for these samples. Chunking bounds working memory while leaving this expansion. With one bounded input, output and worst-case admitted frame, the default byte ceilings total 18 MiB per active worker before application overhead and replay state. Decoding can borrow the frame instead of copying it. A queue needs its own limits for queued inputs and frames awaiting ordered publication. [Parallel codec design](../../docs/architecture/parallel-codec.md)
