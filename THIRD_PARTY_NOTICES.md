# Third-party notices

The following MIT notice applies to cozy-chess 0.3.4 and cozy-chess-types 0.2.2.

MIT License

Copyright (c) 2021 analog-hors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

## BLAKE3

BLAKE3 is used for `.kfdb` header, manifest and chunk digests. The Rust package is dual-licensed
under CC0-1.0 and Apache-2.0. The selected Cargo release is pinned in `Cargo.lock`.

## Revision 2 transform dependencies

RustCrypto chacha20poly1305 0.10.1, getrandom 0.3.4 and zeroize 1.8.2 offer MIT or Apache-2.0 licensing. The zstd 0.13.6 bindings and zstd-safe/zstd-sys use MIT or Apache-2.0; the bundled Zstandard C sources offer BSD-3-Clause or GPL-2.0. The build uses the permissive alternatives. The existing BLAKE3 dependency offers CC0-1.0, Apache-2.0 or Apache-2.0 with LLVM exception. Python reference dependencies are development tools. See their respective distributed notices and the locked Cargo metadata.

## Phase 2C storage dependencies

| Package | License | Role |
| --- | --- | --- |
| redb 2.6.4 | MIT OR Apache-2.0 | Catalog persistence, transactions and read snapshots |
| fs4 0.13.1 | MIT OR Apache-2.0 | Synchronous OS locks; rustix on Unix and windows-sys on Windows |
| tempfile 3.20.0 | MIT OR Apache-2.0 | Private encoded scratch streams and disposable test directories |

BLAKE3 and getrandom are reused for encoded-frame integrity and opaque IDs. The archive retains zstd 0.14.6 and uses the Phase 2B chacha20poly1305 0.10.1 dependency. The 0.11 line resolves to ctutils 0.4.2 at the Rust 1.85 floor. The RustSec fix starts at ctutils 0.4.4, which requires Rust 1.87. [RustSec advisory](https://rustsec.org/advisories/RUSTSEC-2026-0385.html) See both lockfiles for the exact transitive revisions.
