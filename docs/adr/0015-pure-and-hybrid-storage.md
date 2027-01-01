# ADR 15 · Pure and hybrid storage

Status: Proposed

## Context

Users need to know which copy is authoritative.

## Alternatives

Plaintext-only storage; encode every hot read forever

## Decision

Prove pure storage first, then design explicit hybrid source of truth.

## Benefits

Measures codec honestly and keeps durability clear.

## Trade-offs

Replay may be expensive in pure mode.

## Risks

Hybrid snapshots can lag the conventional tier.

## Validation

Compare identical workloads and test stale or interrupted snapshots.

## Revisit when

Benchmarks and use cases justify shipping a hybrid tier.
