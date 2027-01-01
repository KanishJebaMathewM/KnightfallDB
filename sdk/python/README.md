# Python SDK

**Status** — Planned · Phase 8

Provides a Python client for the same versioned resources and supports bounded file streaming without loading an entire object in memory.

- **Planned dependencies** — OpenAPI and a reviewed Python HTTP client.
- **Interface** — Project and record methods, upload and download streams, and query-job handles.
- **Verification** — Test file handling, partial failures, retries and parity with shared contract fixtures.

[Design reference](../../docs/api/rest.md) · [Related contract](../../docs/adr/0013-api-and-sdk-versions.md)
