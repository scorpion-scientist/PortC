# ADR 3 • Immutable revision store

**Accepted for 0.1.0.** Use content-addressed unit facts and observations inside locked, manifest-checked directories. Commit by atomic rename. Preserve history, refuse writes to a manually edited revision and allow rollback. Give local functions project-relative identifiers while binding cache keys to actual commands and locations.

The 128-file edit case reused 127 checks with clean equality. Directory snapshots duplicate data, and a read verifies many files. Add deduplicated blobs or indexed relations if measured volume or inverse queries warrant it. The storage format is not a public compatibility guarantee.
