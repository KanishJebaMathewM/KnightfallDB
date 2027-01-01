# ADR 3 · Canonical move order

Status: Accepted for Phase 1A move ordering. Persisted codec compatibility remains provisional.

## Context

Encoding and decoding must derive identical move ranks.

## Alternatives

SAN ordering; library order

## Decision

Sort by numeric from, to, promotion.

## Benefits

Stable across endianness, locale and engine iteration.

## Trade-offs

Sorting costs work per ply.

## Risks

An adapter might emit duplicates or mishandle promotion.

## Validation

Test deterministic fixtures across targets and an independent decoder.

## Revisit when

Only in a new codec revision with migration fixtures.
