# Draft Phase 1C fixtures

[draft-codec-v1.txt](draft-codec-v1.txt) contains six independently generated candidates: empty, zero and maximum single bytes, `Hello KnightfallDB!`, arbitrary binary with partial-rank padding, and repetitive data that produces multiple games and forced moves. Each record has payload hex, ID, revision, profile, actual bits, padding bits, forced plies, recovered hex and canonical coordinate moves. Slashes delimit games. Rust tests compare every move sequence and decode the reference sequences.

[reference_codec.py](reference_codec.py) uses pinned python-chess 1.11.2. Its seeded corpus uses `random.Random(0x4B463143)`, every single-byte value, all byte values in one chunk, UTF-8, repetitive bytes, a zlib stream, one 1 KiB draw and 64 draws of 2 through 65 bytes. The differential test decodes Python-generated games with Rust, compares Rust's generated games with Python's, and sends Rust's actual move sequences to Python for a second independent decode. Both implementations check usable ranks, exact recovery, game resets and zero padding. The candidate format is a development fixture, with a compatibility decision deferred until Phase 1E.

```sh
python -m pip install --require-hashes -r crates/knightfall-chess/fixtures/reference-requirements.txt
python crates/knightfall-codec/fixtures/reference_codec.py golden
cargo test -p knightfall-codec --locked
cargo test -p knightfall-codec --locked python_chess_codec_differential -- --ignored --nocapture
```

Set `KNIGHTFALL_TEST_PYTHON` to the virtual environment's executable if it differs from `python`. See the [lifecycle policy](../../../docs/specifications/game-lifecycle.md) for departures from strict FIDE adjudication, including bounded games, limited proven deadness and the absence of optional draw claims.

## Phase 1D frames

[draft-frames-v1.txt](draft-frames-v1.txt) appends exact serialized bytes to each candidate Phase 1C fixture. [malformed-frames-v1.txt](malformed-frames-v1.txt) contains shared invalid byte sequences with caller-supplied expected lengths. [reference_frame.py](reference_frame.py) packs and unpacks little-endian integers independently with Python's standard library, then replays with the pinned python-chess reference. It runs the same reproducible 331-payload corpus and checks both directions, exact frame equality, and agreement on shared malformed inputs.

```sh
python crates/knightfall-codec/fixtures/reference_frame.py golden
cargo test -p knightfall-codec --locked --test frames
cargo test -p knightfall-codec --locked python_chess_frame_differential -- --ignored --nocapture
```

Review fixture diffs against the wire contract before accepting changes. The Phase 1E [compatibility decision](../../../docs/adr/0018-codec-compatibility-readiness.md) keeps the format draft.

## Phase 1E verification

[hardening-frames-v1.txt](hardening-frames-v1.txt) adds independent profiles containing an actual promotion, en passant capture, and castle. Their payloads are 80-byte draws 3, 8, and 11 (zero-indexed) from Python `random.Random(0x4B463145)`. The reference confirms each named event from the game state before emitting its fixture. The test checks existing Phase 1D fixtures unchanged and compares the new corpus with fresh independent output.

The expanded comparison adds 2,048 seeded short cases and two larger cases of 2 KiB and 4 KiB to the 331 original cases. Set `KNIGHTFALL_REFERENCE_CASES` to an explicit number for additional local runs. `KNIGHTFALL_PROPERTY_SEED` selects a decimal u32 seed for the separate Rust property suite.
