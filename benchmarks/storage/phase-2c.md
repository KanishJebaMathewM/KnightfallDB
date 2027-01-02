# Phase 2C Windows release results

The CLI ran on Windows GNU in `ProcessCrash` mode on a local filesystem. Each command below ran in a fresh process from the same temporary parent. The checked-in [acceptance script](acceptance.py) generated a zero-filled 10 MiB source, a deterministic 256 KiB high-entropy replacement and an independent disposable local key. The reported latencies are individual wall-clock samples, including process startup, filesystem calls, and any concurrent host workload.

| Command | Elapsed (s) | Result |
| --- | ---: | --- |
| `store init root` | 1.058 | Initialized and opened redb |
| `archive keygen local.key` | 0.115 | Created one temporary key file |
| `store put root demo/file original.bin --compression zstd --encrypt --key-file local.key --idempotency 00000000000000000000000000000001` | 2.346 | Version 1, 40 frames, 9,372 portable bytes |
| `store verify root demo/file --key-file local.key` | 0.350 | Verified version 1 |
| `store get root demo/file recovered.bin --key-file local.key` | 0.345 | Recovered 10,485,760 bytes |
| `store put root demo/file updated.bin --compression zstd --encrypt --key-file local.key --expected 1` | 2.257 | Version 2, 1 frame, 1,041,154 portable bytes |
| `store get root demo/file latest.bin --key-file local.key` | 2.365 | Recovered 262,144 bytes |
| `store get root demo/file historical.bin --version 1 --key-file local.key` | 0.357 | Recovered 10,485,760 historical bytes |
| Repeat version 1 put with the same operation ID | 0.180 | Existing version 1 and two total committed versions |
| Repeat replacement with stale expected head 1 | 0.186 | Controlled conflict, exit 1 |
| `store verify root demo/file --key-file local.key` | 1.947 | Version 2 remained valid |

Independent SHA-256 verification matched both recovered copies of the original against `e5b844cc57f57094ea4585e235f36c78c1cd222262bb89d53c94dcb4d6b3e55d`. The replacement matched `6c160183df7564aaa30a7a38c476b2a55ffcdc2eb6039831158e6ffbcacf472b`. The encrypted frame length depends on the fresh archive nonce and chess move sequences, so the same input can yield a different portable byte count on a later run.

The integration suite separately injects an error just before catalog commit. The previous head and immutable version survive a catalog reopen. A second case injects loss of the successful reply after commit and verifies that retry returns the persisted version with no duplicate. [Failure-injection test](../../crates/knightfall-catalog/tests/publication.rs)

## Storage and catalog measurements

The release `storage_bench --quick 2` run completed 64 put and recovery pairs across all four profiles, both data shapes, and 96 B, 1 KiB, 64 KiB and 256 KiB. It retained two versions of each resource and compared every recovered byte. The table shows the first 256 KiB version. Frame bytes count only authoritative object files, while redb retains the manifest and receipts separately. The redb file length in these small roots was 1,589,248 bytes. A single timing run under concurrent host workload provides no throughput guarantee.

| Profile | Input | Put (ms) | Recover (ms) | Write staging (ms) | File sync (ms) | Link (ms) | redb put (ms) | Frame bytes | Two versions (bytes) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| raw | Records | 1692.214 | 1739.141 | 2.603 | 8.408 | 0.992 | 34.347 | 959,484 | 1,918,968 |
| raw | High entropy | 1749.970 | 1134.467 | 3.262 | 44.022 | 1.084 | 278.643 | 1,040,948 | 2,081,896 |
| compressed | Records | 123.225 | 1.937 | 0.628 | 16.411 | 0.897 | 93.525 | 338 | 676 |
| compressed | High entropy | 2301.507 | 2175.555 | 12.458 | 24.786 | 0.890 | 493.384 | 1,040,282 | 2,080,564 |
| encrypted | Records | 1929.918 | 2054.742 | 5.049 | 9.532 | 3.229 | 29.848 | 1,039,858 | 2,081,030 |
| encrypted | High entropy | 2248.637 | 2839.056 | 2.743 | 9.442 | 3.513 | 53.052 | 1,040,104 | 2,082,886 |
| combined | Records | 71.353 | 2.320 | 0.667 | 10.057 | 1.688 | 29.773 | 372 | 748 |
| combined | High entropy | 2250.499 | 1863.939 | 5.223 | 9.954 | 2.484 | 35.579 | 1,042,364 | 2,083,948 |

The stage-write interval includes staging creation and digest calculation. The file-sync interval includes the flush and close before link publication. The link interval includes staging cleanup. The enclosing persist interval also includes verified rereads and receipt bookkeeping. The [archive transform measurements](../codec/archive-profiles.md) separate compression and encryption from chess encoding.

The writer contention probe performed eight publications per writer, with two redb commits for each successful put. One writer performed 16 transactions in 1,659.214 ms at 97.109 ms of mean transaction time per put. Four simultaneous writers performed 64 transactions in 2,523.079 ms at 219.959 ms of mean transaction time per put. These times include time waiting for the redb writer and the configured durability calls.

The larger release run yielded the following verified samples for unencrypted profiles. The 10 MiB encrypted and compressed acceptance is reported above. Windows reported a process peak working set to date of 39,256,064 bytes during the larger run and 13,627,392 bytes late in the quick run. These sampled process-wide peaks include the harness and do not isolate individual profile allocations.

| Profile | Input | Original bytes | Put (ms) | Recover (ms) | Frame bytes |
| --- | --- | ---: | ---: | ---: | ---: |
| raw | Records | 1,048,576 | 6057.408 | 5952.425 | 3,982,310 |
| raw | Records | 10,485,760 | 63811.033 | 64561.607 | 40,401,568 |
| raw | High entropy | 1,048,576 | 8659.154 | 4443.411 | 4,166,252 |
| raw | High entropy | 10,485,760 | 69539.379 | 82955.420 | 41,649,898 |
| compressed | Records | 1,048,576 | 201.060 | 9.248 | 1,328 |
| compressed | Records | 10,485,760 | 2133.692 | 120.375 | 13,282 |
| compressed | High entropy | 1,048,576 | 14618.120 | 14341.736 | 4,163,248 |
| compressed | High entropy | 10,485,760 | 45721.717 | 86555.985 | 41,658,032 |
