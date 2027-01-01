# ADR 14 · Persisted compatibility

Status: Proposed

## Context

Archives must survive tool upgrades.

## Alternatives

Auto-detect unknown formats; in-place upgrades

## Decision

Explicit identifiers, fail-closed reading and verified copy migrations.

## Benefits

Prevents ambiguous decoding.

## Trade-offs

Old readers and test fixtures need ongoing maintenance.

## Risks

Early drafts may be mistaken for stable bytes.

## Validation

Keep golden fixtures and prove independent read/restore.

## Revisit when

Only after explicit compatibility policy review.
