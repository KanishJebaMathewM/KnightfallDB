# ADR 12 · Transform boundaries

Status: Proposed

## Context

Encoding alone provides no secrecy.

## Alternatives

Coupled codec and cipher; plaintext duplicates

## Decision

Compress when permitted, encrypt with established AEAD, encode last.

## Benefits

Independent tests and portable codec reuse.

## Trade-offs

Metadata must bind transform settings and order.

## Risks

Nonce misuse or compression side channels.

## Validation

Require security review, authenticated framing and negative tests.

## Revisit when

Profiles change through explicit versioning only.
