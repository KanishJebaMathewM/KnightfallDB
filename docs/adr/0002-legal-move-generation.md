# ADR 2 · Legal move generation

Status: Proposed

## Context

Codec correctness depends on standardized legal moves.

## Alternatives

Custom generator; other Rust chess libraries

## Decision

Evaluate cozy-chess behind a standard-chess normalization adapter.

## Benefits

Separates chess-rule implementation from storage framing.

## Trade-offs

Library encodings still need translation.

## Risks

Castling representations or rule differences alter ranked moves.

## Validation

Compare independent fixtures and edge cases.

## Revisit when

Library maintenance or correctness no longer meets release needs.
