# ADR 10 · Self-hosted first

Status: Proposed

## Context

Durability and portability precede managed operations.

## Alternatives

Hosted-first; desktop-only

## Decision

Target local/self-hosted deployment before multitenancy.

## Benefits

Reproducible setup and operator control.

## Trade-offs

Hosted auth and control-plane scaling come later.

## Risks

Local defaults accidentally used for remote workloads.

## Validation

Validate secure configuration and backup restoration.

## Revisit when

Hosted needs are established with an audited design.
