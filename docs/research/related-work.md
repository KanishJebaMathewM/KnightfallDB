# Related work

This comparison describes public upstream documentation. License notes apply to the cited project or service, and do not establish the terms for every optional dependency, asset, or SDK.

| Project | Documented mechanism and relevance | License evidence |
| --- | --- | --- |
| [WintrCat/chessencryption](https://github.com/WintrCat/chessencryption) | Converts files to and from playable chess games. Prior art for reversible chess representation. Its name does not establish cryptographic confidentiality. | MIT in repository |
| [Gambit](https://github.com/gs-verified/Gambit) | Lossless file-to-PGN encoder, with a Go implementation and byte-identical Rust port described by upstream. A valuable independent comparator for portable encoding. | No repository-level reuse license located in reviewed listing |
| [chess-steg](https://github.com/jes/chess-steg) | Short message tool. Its README describes skipping some draw rules and notes possible terminal-game limits. Useful historical example for rule and compatibility choices. | No repository-level reuse license located in reviewed listing; individual assets may differ |
| [gitdb](https://github.com/3x-haust/gitdb) | GitHub-backed row storage with a SQL interface and commits on writes. Relevant to history atop an unconventional provider. | MIT in README |
| [Pentaract](https://github.com/Dominux/Pentaract) | File storage using Telegram as a backend. Illustrates a provider-dependent architecture and attendant retention, authorization and availability concerns. | MIT in repository |
| [SQLite](https://sqlite.org/whentouse.html) | Embedded relational engine and transactional baseline for local database workloads. | [Public domain dedication](https://sqlite.org/copyright.html) |
| [PostgreSQL](https://www.postgresql.org/about/) | Client/server relational system with mature constraints, concurrency and operational tooling. Comparison point for semantics and developer expectations. | [PostgreSQL License](https://www.postgresql.org/about/licence/) |
| [Apache DataFusion](https://github.com/apache/datafusion) | Extensible Arrow-based query engine. Proposed query component over KnightfallDB snapshots and row decoding. | Apache-2.0 |
| [redb](https://github.com/cberner/redb) | Embedded Rust key-value store and proposed transaction foundation. Baseline with raw binary values isolates codec overhead. | MIT OR Apache-2.0 |
| [Dolt](https://github.com/dolthub/dolt) | SQL database with Git-style branching and history. Comparison for visible versions, diffs and conflict policy. | Apache-2.0 |
| [SheetDB](https://sheetdb.io/) | Managed JSON REST interface to Google Sheets. UX comparator for API exposure over an alternative backend. | [Hosted service terms](https://sheetdb.io/rules-and-regulations). An open-source server license was not verified. |

Legal-move rank encoding, independently framed compression, authenticated encryption, transactional metadata, and columnar analytical execution are established techniques. The proposed research is their integration around independently recoverable encoded bytes, including the cost of replay, reproducible compatibility, safe parallel chunks, crash-safe visibility, and transparently measured trade-offs. This foundation uses original code and does not import implementations from the comparison projects.
