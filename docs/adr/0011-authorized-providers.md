# ADR 11 · Authorized providers

Status: Proposed

## Context

Provider terms and guarantees differ.

## Alternatives

Unauthorized writes; provider-specific core

## Decision

Adopt explicit capabilities and authorized storage only.

## Benefits

Provider-independent core and enforceable guarantees.

## Trade-offs

Adapters require separate proof.

## Risks

A provider might change limits, permissions or durability.

## Validation

Check terms, authorization and provider conformance.

## Revisit when

Written authorization and required capabilities permit adding an adapter.
