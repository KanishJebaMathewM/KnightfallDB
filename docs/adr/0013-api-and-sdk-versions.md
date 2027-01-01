# ADR 13 · API and SDK versions

Status: Proposed

## Context

Clients need a stable contract while storage evolves.

## Alternatives

Versionless routes; tie SDK to container

## Decision

Use /v1 plus independently versioned SDKs and file formats.

## Benefits

Clear compatibility and migration paths.

## Trade-offs

Maintainers own a documented overlap window.

## Risks

Unsupported clients may assume broader capabilities.

## Validation

OpenAPI snapshots and acceptance tests across supported clients.

## Revisit when

A breaking feature requires a new version or capability.
