# Issue plan

| Suggested labels | Scope | Acceptance evidence |
| --- | --- | --- |
| codec, testing, good first issue | Introduce normalized move adapter | Initial-position order and fixtures for castling, promotion and en passant |
| codec, research | Resolve automatic dead-position termination | Chosen profile and independently tested rule behavior |
| codec, testing | Fixed-bit chunk round trips | Golden fixtures, malformed rank cases, forced-move and padding coverage |
| architecture, storage | Binary container reader/writer and independent fixture reader | Round trips, checked limits, incompatible revision and corruption tests |
| storage, testing | redb plus local provider commit protocol | Failpoints around stage/flush/commit, orphan safety and verified restore |
| performance, codec | Ordered bounded jobs | Backpressure and cancellation tests, 10 MiB then 100 MiB and 1 GiB results |
| database | Catalog and typed transactions | Snapshot, key constraints, migration and history tests |
| query-engine, security | Read-only DataFusion provider | Verified pushdown and tenant access controls, timeout and memory tests |
| object-storage | Multipart, versions and range | Crash and retry tests with byte-exact recovery |
| security, architecture | Hosted boundary and key lifecycle | OpenAPI permissions, isolation matrix, rotational and revocation tests |
| documentation, help wanted | Studio, SDK and operator flows | Usable documented workflows and access review |
| research, performance | Hybrid modes, alternative codecs, provider study | Reproducible comparison with the fixed-bit pure baseline |
| security, testing | Hardening and compatibility | Recovery drills, independent decode, fuzzing, security and dependency reviews |
