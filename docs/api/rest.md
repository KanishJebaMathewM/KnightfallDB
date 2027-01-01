# Proposed REST and SDK contract

Use `/v1` and JSON, except raw upload parts and streamed download/result bodies. Every project route verifies bearer credentials, tenant membership and scope. Organization administration uses an interactive identity and role, not a project key. Use opaque resource IDs and UTC RFC 3339 timestamps. All byte counts and i64 values exposed in JSON are decimal strings. Opaque cursor is authorization-bound and snapshot-bound. Default page 50, maximum 200. Invalid or expired cursors fail explicitly. Responses use `X-Request-Id` for correlation.

| Resource relative to /v1 | Requests and representative result | Scope |
| --- | --- | --- |
| /projects | GET list, POST {name, organization_id} → {id, name} | organization role |
| /projects/{p}/keys | POST {name, scopes, expires_at} → {id, secret, expires_at}; DELETE /{id} | keys:manage |
| /projects/{p}/tables | GET list, POST {name, columns, primary_key} → {id, schema_version} | schema:read/write |
| /projects/{p}/tables/{t}/records | GET page; POST {values} → {id, version, values}; PATCH and DELETE /{id} with If-Match | records:read/write |
| /projects/{p}/query | POST {sql, parameters, timeout_ms} → 202 {job_id, state} | query:run |
| /projects/{p}/buckets | POST {name} → {id, name}; GET list | objects:read/write |
| /projects/{p}/objects | GET filter by bucket_id and prefix; GET /{id} optionally with version or Range; DELETE /{id} with If-Match | objects:read/write |
| /projects/{p}/uploads | POST {bucket_id, object_key, length} → {id, part_bytes, state}; PUT /{id}/parts/{ordinal} with digest; POST /{id}/complete; DELETE /{id} | objects:write |
| /projects/{p}/jobs | GET /{id} or /{id}/result; POST /{id}/cancel | job owner or delegated access |
| /projects/{p}/snapshots | POST {name} → {id, commit_id}; GET list; POST /{id}/restore | snapshots:read/write |
| /projects/{p}/metrics | GET with bounded time range and aggregation resolution | metrics:read |
| /projects/{p}/exports | POST {resource_id, version_id, format} → {job_id, state} | exports:write |

Lists return `{data: [], next_cursor: null}`. Errors use `{error: {code, message, request_id, retryable}}`. Codes include `invalid_argument` (400), `unauthenticated` (401), `forbidden` (403), `not_found` (404, including concealed objects), `conflict` (409), `precondition_failed` (412), `limit_exceeded` (413), `invalid_range` (416), `integrity_failed` (422 for rejected imports), `rate_limited` (429), and `unavailable` (503). Existing committed-object corruption is an availability failure and pages an operator. Never return internal paths, SQL values, or secret material in errors.

For create, completion, restore and export accept `Idempotency-Key`, scope it to principal, project and operation, and bind it to the validated request digest. Same key and request return the previous outcome, differing data returns conflict. Document the retention window before release. Retry safe/idempotent calls after transport loss, 429 or 503 using backoff and Retry-After. Per-principal and project limits cover calls, storage bytes, concurrent queries and codec jobs. Require conditional version headers for destructive updates. Upload transitions are open → finalizing → committed, with failed, aborted and expired terminals. Completion validates the ordered contiguous parts. Jobs transition queued → running → succeeded or failed, with cancelling → cancelled when cancellation wins before commit. Successful commits take precedence over late cancellation.

Add compatible fields within v1, with unknown response fields tolerated. Unknown write fields and unsupported capabilities fail validation. Breaking HTTP changes require a new major prefix and a published migration window. SDK releases follow their own semver, with explicit supported API versions. OpenAPI and compatibility tests precede shipping.

These examples illustrate planned interfaces. The service and SDKs are unpublished.

```http
GET /v1/projects/example/tables HTTP/1.1
Host: knightfall.example.invalid
Authorization: Bearer <project-token-from-runtime>
```

```typescript
const headers = { Authorization: "Bearer " + process.env.KNIGHTFALL_TOKEN };
const response = await fetch(baseUrl + "/v1/projects/example/tables", { headers });
if (!response.ok) throw new Error("Request failed: " + response.status);
const page = await response.json();
```

```python
from os import environ
from urllib.request import Request, urlopen

request = Request(base_url + "/v1/projects/example/tables")
request.add_header("Authorization", "Bearer " + environ["KNIGHTFALL_TOKEN"])
with urlopen(request, timeout=10) as response:
    body = response.read()
```
