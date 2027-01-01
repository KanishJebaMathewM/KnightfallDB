# ADR 9 · Independent chunks

Status: Proposed

## Context

Moves within a game depend on prior position.

## Alternatives

One continuous game stream; parallel replay inside a game

## Decision

Parallelize independent chunks in bounded worker queues.

## Benefits

Ordered streaming, resumability, resource caps.

## Trade-offs

Small chunks increase overhead and may hurt compression.

## Risks

A reorder buffer could starve progress.

## Validation

Verify resource high-water marks and failed-worker cleanup.

## Revisit when

Experiments justify a different chunk size strategy or scheduling model.
