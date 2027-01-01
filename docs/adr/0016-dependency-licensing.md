# ADR 16 · Dependency licensing

Status: Proposed

## Context

A public service can integrate software with different obligations.

## Alternatives

Unreviewed dependencies; custom versions of every library

## Decision

Review compatible licenses, notices, provenance and transitive features before adoption.

## Benefits

Reduces redistribution and maintenance risk.

## Trade-offs

Some otherwise useful packages may be unavailable.

## Risks

Forks or features can introduce different terms.

## Validation

Audit exact artifacts, license metadata and required notices. Phase 1A records the [MIT dependencies](../../THIRD_PARTY_NOTICES.md) and installs the independent GPL-3.0-or-later reference only for testing.

## Revisit when

Change in distribution model or dependency terms.
