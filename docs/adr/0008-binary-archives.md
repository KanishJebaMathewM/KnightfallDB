# ADR 8 · Binary archives

Status: Proposed

## Context

Many per-game files make indexing and portability expensive.

## Alternatives

Raw PGN persistence; general archive wrappers

## Decision

Use versioned binary .kfdb framing and PGN interchange with a sidecar.

## Benefits

Bounded parsing and direct chunk addressing.

## Trade-offs

Independent readers must implement a wire specification.

## Risks

A revision mistake strands archives.

## Validation

Verify compatibility and reject malformed fixtures independently.

## Revisit when

Measured binary overhead or portability demands a new revision.
