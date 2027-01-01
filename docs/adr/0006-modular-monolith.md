# ADR 6 · Modular monolith

Status: Proposed

## Context

Phase 0 has no evidence of independently scaled services.

## Alternatives

Microservices; fully embedded only

## Decision

Deploy one modular service around reusable data-plane crates.

## Benefits

Fewer network and distributed commit assumptions.

## Trade-offs

CPU and I/O need explicit local admission controls.

## Risks

One process fault affects multiple operations.

## Validation

Measure bounded concurrency and failure recovery.

## Revisit when

Telemetry shows justified isolation or scaling requirements.
