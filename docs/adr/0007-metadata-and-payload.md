# ADR 7 · Metadata and payload

Status: Proposed

## Context

Large payload durability spans a catalog and provider.

## Alternatives

Single file only; provider listings as authority

## Decision

Publish transactional manifests after durable immutable blocks.

## Benefits

Atomic visibility with verifiable reachability.

## Trade-offs

Orphan recovery and lease semantics add work.

## Risks

Premature GC or failed flush loses reachable data.

## Validation

Kill/restart at every boundary and simulate write loss.

## Revisit when

A proven alternative gives stronger durability with lower complexity.
