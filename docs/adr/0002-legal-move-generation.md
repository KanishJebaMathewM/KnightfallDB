# ADR 2 · Legal move generation

Status: Accepted for Phase 1A

## Context

Codec correctness depends on standardized legal moves.

## Alternatives

Custom generator; other Rust chess libraries

## Decision

Use [cozy-chess 0.3.4](https://docs.rs/crate/cozy-chess/0.3.4) behind the standard-chess adapter, with cozy-chess-types 0.2.2 as its only locked dependency for both runtime and build. Both are MIT and use Rust edition 2021. Preserve the [upstream notice](../../THIRD_PARTY_NOTICES.md). The package metadata has no explicit Rust version floor. The workspace tests stable across Windows, Linux and macOS and checks its declared 1.85 baseline in Linux CI. The adapter requires no platform-specific features.

## Benefits

Separates chess-rule implementation from storage framing.

## Trade-offs

Library encodings still need translation.

## Risks

The [release history](https://github.com/analog-hors/cozy-chess#changelog) documents previous fixes for en passant FEN validation and no-move mate/stalemate handling. The 0.3.4 package dates to April 2024, so monitor maintenance and advisories before a format commitment. Standard castling must translate the documented king-to-rook representation. Built-in game status is outside the adapter contract.

## Validation

Compare canonical tuples against [python-chess](../../crates/knightfall-chess/README.md) on curated and replayed positions. Revalidate perft and edge cases on any generator update. Keep the reference out of the Rust dependency graph.

## Revisit when

Library maintenance or correctness no longer meets release needs.
