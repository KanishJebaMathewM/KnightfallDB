# ADR 5 · Analytical queries

Status: Proposed

## Context

Analytical engines need columnar batches and query planning.

## Alternatives

Handwritten SQL; embedded SQL over duplicate data

## Decision

Use DataFusion and Arrow through an authorized snapshot provider.

## Benefits

Reuse planner and columnar execution.

## Trade-offs

Provider control and decode costs remain.

## Risks

External scans or inaccurate pushdown could violate policy or results.

## Validation

Differential queries, AST restrictions and snapshot/limit tests.

## Revisit when

Plans cannot enforce mandatory access or memory semantics.
