# ADR 4 · Transactional persistence

Status: Proposed

## Context

The local catalog needs durable commits and stable snapshots.

## Alternatives

SQLite; custom WAL

## Decision

Pilot redb for single-node transactional metadata and small encoded rows.

## Benefits

Reuse embedded transaction machinery.

## Trade-offs

Writer serialization and external provider coordination.

## Risks

Provider and catalog durability differ.

## Validation

Inject failures and measure contention and restart recovery.

## Revisit when

Writer contention or recovery cannot meet a measured workload.
