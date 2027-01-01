# Codec fuzzing

The isolated [fuzz workspace](Cargo.toml) uses cargo-fuzz 0.13.1 and libFuzzer 0.4.12. Rust 1.85 and stable workspace builds exclude it. The hosted job uses Linux, nightly, AddressSanitizer, and debug and overflow checks retained by cargo-fuzz. A per-input timeout and RSS cap keep slow or growing runs observable. The target-specific codec caps bound frame input, expected output, game and move counts, representation size and work before replay. These checks complement coverage-guided input generation.

| Target | Main invariant |
| --- | --- |
| `payload` | In-memory and binary paths recover the same bytes and frame |
| `frame` | Arbitrary bytes produce controlled errors or a canonical frame |
| `word` | A numeric word is structurally accepted exactly in the allowed ranges |
| `boundary` | Inserting game boundaries never silently truncates recovery |
| `replay` | Structurally valid move words still pass independent semantic checks |
| `context` | Unsupported IDs, revisions and profiles fail before reading the frame |
| `limits` | Tight input, work and output budgets fail predictably |
| `mutation` | Corrupted or shortened generated frames reject or re-encode exactly |

The [seed generator](seed.py) builds working corpora from committed canonical and malformed frames. Newly discovered corpora and crash artifacts stay outside Git unless reduced to reviewed regression cases. The [CI workflow](../.github/workflows/codec-verification.yml) runs a bounded smoke campaign for each target and allows longer manual runs.

```sh
rustup toolchain install nightly --profile minimal
cargo +stable install cargo-fuzz --version 0.13.1 --locked
cargo +nightly fetch --locked --manifest-path fuzz/Cargo.toml
python3 fuzz/seed.py
cargo +nightly fuzz run frame -- -seed=1262891333 -max_len=1024 -timeout=4 -rss_limit_mb=2048 -max_total_time=60 -print_final_stats=1
cargo +nightly fuzz run frame fuzz/artifacts/frame/crash-ARTIFACT_HASH
cargo +nightly fuzz tmin frame fuzz/artifacts/frame/crash-ARTIFACT_HASH
```

Repeat with the original toolchain and target for diagnosis. Use the original seed and corpus to reproduce a campaign, and a concrete artifact to reproduce a failing input. Convert minimized failures to named assertions against public APIs before closing the issue. Finite fuzz runs supply evidence about exercised paths. They cannot establish absence of faults. [Rust Fuzz Book](https://rust-fuzz.github.io/book/cargo-fuzz/setup.html)

## Initial campaign

The [Phase 1E Linux campaign](https://github.com/KanishJebaMathewM/KnightfallDB/actions/runs/53161011307) ran on x86_64 with rustc 1.103.0-nightly (`6537fe452`) and AddressSanitizer. Each target reported 13 seconds of execution, for 104 seconds in total, plus build and setup time. The targets executed 5,904,718 inputs. No crashes, timeouts, sanitizer findings or RSS-limit failures were reported. Most executions were in the small move-word target.

| Target | Executions | Seed files | Final corpus files | Peak RSS reported by libFuzzer (MB) |
| --- | ---: | ---: | ---: | ---: |
| payload | 2,558 | 9 | 398 | 385 |
| frame | 142,870 | 26 | 219 | 402 |
| word | 5,530,679 | 48 | 61 | 475 |
| boundary | 8,242 | 9 | 647 | 395 |
| replay | 30,891 | 25 | 184 | 400 |
| context | 86,848 | 9 | 237 | 395 |
| limits | 91,806 | 9 | 236 | 399 |
| mutation | 10,824 | 9 | 649 | 390 |

These are on-disk corpus counts, including retained seeds. RSS includes libFuzzer, sanitizer overhead and corpus memory. Coverage and counts can differ across campaigns. Longer coverage-guided runs and additional workload-scale tests remain useful before stabilizing the archive.

The Phase 2 archive targets add `archive_header` for revision 1 and revision 2 structure and authorized replay, and `archive_transform` for bounded Zstandard streams assembled into valid outer frames. They share the Linux AddressSanitizer workflow and preserve the existing codec targets.


## Phase 2B run

Linux AddressSanitizer ran every target for 13 seconds of reported search, 130 seconds in total. Seed `1262891333` and the default 1,024-byte fuzz input cap apply. No crashes, timeouts or sanitizer findings were reported. The two archive targets executed 766,835 inputs between them. The whole campaign executed 6,377,853, most in the move-word target. [Hosted run](https://github.com/KanishJebaMathewM/KnightfallDB/actions/runs/53177535041)

| Target | Executions | Seeds | Final corpus files | Peak RSS (MB) |
| --- | ---: | ---: | ---: | ---: |
| payload | 2,402 | 9 | 414 | 384 |
| frame | 141,998 | 26 | 211 | 402 |
| word | 5,236,174 | 48 | 61 | 474 |
| boundary | 8,528 | 9 | 667 | 397 |
| replay | 30,427 | 25 | 178 | 399 |
| context | 83,695 | 9 | 229 | 394 |
| limits | 98,171 | 9 | 231 | 398 |
| mutation | 9,623 | 9 | 698 | 392 |
| archive_header | 716,756 | 6 | 94 | 506 |
| archive_transform | 50,079 | 2 | 931 | 438 |

Peak RSS includes sanitizer and corpus overhead. A short seeded campaign supplies regression evidence but cannot establish absence of faults. Longer campaigns and broader archive workloads remain useful before stabilization.
