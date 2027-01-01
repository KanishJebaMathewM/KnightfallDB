# KnightfallDB chess adapter

`Position::initial` starts standard chess. `legal_moves` returns a sorted vector of checked `NormalizedMove` values. `NormalizedMove::try_new` validates numeric fields, `validate_move` checks them against the current position, and `play` applies a legal move without changing the position on rejection. The public adapter exposes no FEN constructor or cozy-chess types.

The order is numeric `(from, to, promotion)`, with `a1 = 0`, `h8 = 63`, and promotion codes none/knight/bishop/rook/queen = 0/1/2/3/4. Castling uses the king's final square and rejects the library's king-to-rook aliases as public input. En passant uses the capturing pawn's destination. Sorting and duplicate rejection happen after normalization. See the [codec draft](../../docs/specifications/chess-codec.md#legal-move-order).

## Fixtures and independent validation

[positions.txt](fixtures/positions.txt) contains 17 labeled FENs consumed only by tests. [initial-order.txt](fixtures/initial-order.txt) is a candidate fixture with the full canonical initial list. Tests exercise captures, pawn and knight moves, check and pins, double check, all four castles and rook placement, castling rights loss and transit attacks, en passant expiry and discovered check, all promotion choices in both colors with and without capture, mate/stalemate, duplicate and invalid values, and reversible conversion of every generated move in each curated position.

Perft traverses the adapter's public move generation and application. It asserts initial counts `20, 400, 8902, 197281` at depths 1–4 and Kiwipete `48, 2039, 97862` at depths 1–3. These counts measure move-tree size. The separate differential test compares every sorted numeric tuple. [Perft reference results](https://www.chessprogramming.org/Perft_Results)

The Rust differential test invokes [reference_moves.py](fixtures/reference_moves.py) as a subprocess. The script uses [python-chess 1.11.2](https://pypi.org/project/chess/1.11.2/), Python 3.8+ and the complete legal sets from its standard chess board. It visits the curated FENs and 24 fixed-seed histories up to 96 plies. Rust compares each full ordered set from the original FEN and from its own replay of the selected moves. On mismatch the assertion prints the fixture or game/ply and FEN. The reference is independently published under GPL-3.0-or-later and is installed only for testing. Rust has no reference dependency and the project does not distribute the Python package.

With Python and pip available, install the pinned reference in a development virtual environment and run these commands from the repository root.

```sh
python -m pip install --require-hashes -r crates/knightfall-chess/fixtures/reference-requirements.txt
cargo test -p knightfall-chess --locked python_chess_differential -- --ignored --nocapture
```

Set `KNIGHTFALL_TEST_PYTHON` if the environment interpreter is outside PATH. The standard Cargo test command runs the Rust-only tests. The Linux CI matrix entry also runs the Python comparison.

## Bounded game replay

`Game::default()` starts from standard chess with the 256-ply limit. Generate canonical legal moves from `Game::position()`, then apply them with `Game::play`. The returned outcome distinguishes a chess result from an administrative cutoff. `Game::reset` starts a new game under the same configuration. The [256-ply fixture](fixtures/administrative-limit.txt) fixes a complete standard-start replay from the seeded reference corpus. See the [lifecycle contract](../../docs/specifications/game-lifecycle.md) and [dead-position decision](../../docs/adr/0017-dead-position-termination.md).

The same differential command above runs the lifecycle reference alongside the Phase 1A comparison. [reference_lifecycle.py](fixtures/reference_lifecycle.py) compares all position identity fields, independent clocks, exact repetition counts and outcome precedence through curated snapshots and reproducible complete histories. python-chess supplies separate rule queries. The reference composes them using the draft profile's precedence and supplies the codec's administrative limit. The draft profile intentionally recognizes fewer dead positions than python-chess's material predicate, and ranks fivefold repetition ahead of the 75-move draw when they coincide. Unknown deadness and PGN interoperability remain open.
