# Engineering instructions

Start with [STATUS.md](STATUS.md) and the ADRs and specifications linked from [README.md](README.md). Keep the codec independent of async I/O, storage, and authentication. Preserve deterministic output and explicitly version any incompatible persisted behavior. Use checked sizes, bounded work, and typed failure paths. Keep dependencies minimal and review maintenance, license, transitive features, advisories, and compiler compatibility before adoption.

Test relevant edge cases at the normal entry point. Add golden and malformed fixtures for format changes and recovery tests for commit changes. Never report unrun tests or theoretical estimates as measurements. Keep documentation and compatibility fixtures synchronized. Use synthetic test payloads and keep credentials, tenant data, and keys out of logs and git. Rely on maintained libraries for security primitives.

Use main as the default publication branch. Validate changes before pushing and preserve published history. Completion requires applicable fmt, clippy, tests, build, diff and secret checks, plus a status update with any open validation gaps.
