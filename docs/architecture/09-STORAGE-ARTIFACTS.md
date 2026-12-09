# AgyBridge vNext — Storage, Artifacts and Recovery

Status: Draft architecture specification

## 1. Purpose
Provide durable, integrity-verified, resource-aware storage for session state, execution evidence, source snapshots, multimedia artifacts, models and derived indexes. Prevent uncontrolled storage growth and avoid treating temporary filesystem state as durable recovery infrastructure.

## 2. Storage Domains
Separate authoritative transactional metadata, immutable managed artifacts, versioned workspace snapshots, persistent execution logs, rebuildable indexes and bounded temporary scratch storage. Each domain has explicit ownership, durability, capacity and retention requirements. SQLite is the proposed metadata store. Large binary content remains in managed filesystem storage.

## 3. Storage Location
Use persistent application-managed storage for authoritative state and recovery objects. Do not place durable checkpoint history exclusively in operating-system temporary directories. Detect filesystem boundaries, available capacity, permissions and supported atomic operations. Make storage roots configurable through validated user-controlled settings. Temporary storage must be explicitly classified as disposable or recoverable.

## 4. Artifact Identity
Represent managed artifacts through opaque identifiers and full content digests. Record byte length, media type, integrity state, creation time, producing operation, authorized ownership and applicable retention class. A content digest establishes content identity, not permission to access that content. Physical deduplication must not disclose information across unauthorized scopes.

## 5. Artifact Publication
Reserve expected capacity before accepting large writes. Stage incoming bytes in managed temporary storage. Validate length, supported format and content digest. Publish immutable content atomically where supported, with explicit durability handling. Commit authoritative references only after required content publication succeeds. Reconcile incomplete staged files and unreferenced published content after interruption. Do not report successful artifact registration before required persistence is established.

## 6. Transfer and Resumption
Support bounded chunked transfers for large artifacts. Associate transfers with authorized artifact or upload identities. Validate ordered byte ranges, received lengths and final digest. Persist sufficient transfer progress for safe resumption where supported. Reject incompatible partial content. Never publish incomplete content as a valid artifact. Provider attachment delivery is a separate lifecycle from local artifact persistence.

## 7. Storage Quotas
Maintain configurable quotas for managed artifacts, workspace snapshots, execution logs, indexes and temporary computation. Apply per-session or per-project budgets where appropriate. Reserve capacity before large operations. Account for concurrent reservations and actual usage. Preserve emergency free-space capacity for metadata persistence and recovery. Reject or queue work when capacity requirements cannot be met. Report the limiting resource and authorized remediation options.

## 8. Storage Accounting
Track physical usage, logical references, reserved capacity and reclaimable content independently. Shared content may have multiple authorized references while occupying one physical object. Avoid counting deduplicated content multiple times in physical capacity calculations. Reconcile recorded usage against observed filesystem state. Include temporary staging, database journals and snapshot objects in capacity monitoring.

## 9. Snapshot Coverage
Use Git-based snapshots for suitable source and configuration files. Large models, generated media, build outputs and disposable caches require explicit storage classifications rather than automatic inclusion. Preserve user-defined snapshot exclusions across runtime initialization. Apply policy-aware inclusion rules and record coverage manifests. Existing tracked content must be considered when changing exclusion policies. A snapshot cannot claim coverage of excluded or unavailable files.

## 10. Checkpoint Creation
Check available storage and required snapshot coverage before creation. Coordinate applicable workspace writers. Persist a stable checkpoint identifier, workspace ownership, parent relationship, snapshot manifest and integrity state. Verify required checkpoint durability before allowing operations that depend on recoverability. Failed mandatory checkpoint creation blocks the dependent mutation. Snapshot deduplication must preserve meaningful operation associations and recovery provenance.

## 11. Workspace Restoration
Authorize restoration against the owning workspace and checkpoint. Inspect affected files, external changes and active writers. Establish a verified pre-restoration recovery point when required. Coordinate or quiesce conflicting operations. Apply a validated restoration plan, preserving unrelated content according to explicit policy. Verify restored content against the coverage manifest. Persist restoration outcome and recovery evidence. Do not claim atomic or complete restoration when the underlying mechanism provides only partial guarantees.

## 12. Persistent Execution Logs
Store large execution output in bounded durable segments with stable byte offsets and stream metadata. Apply retention, compression and rotation without silently changing the meaning of existing offsets. Explicitly report unavailable ranges. Associate logs with operation ownership and execution attempts. Separate complete retained evidence from compact summaries delivered to conversations.

## 13. Retention and Garbage Collection
Define independent retention classes for raw evidence, generated artifacts, reusable models, execution logs, snapshots, indexes and scratch files. Preserve objects referenced by active operations, authorized retained memory and required recovery points. Collect unreferenced objects through a staged, auditable process. Coordinate garbage collection with concurrent references and transfers. Do not silently remove user-owned files outside managed storage. Provide storage inspection and authorized cleanup controls.

## 14. Backup and Restoration
Use a database-supported consistent backup mechanism with a versioned artifact and snapshot manifest. Verify referenced object availability and content integrity. Store backups according to configured durability and retention requirements. Restore into a separate validation location before replacing authoritative state. Document excluded resources and recovery limitations. Test restoration regularly as part of release acceptance.

## 15. Integrity and Corruption Handling
Verify artifact digests during publication and selected retrieval or maintenance operations. Distinguish missing, corrupt, inaccessible, incomplete and expired content. Quarantine invalid managed objects where appropriate. Preserve diagnostic evidence and avoid overwriting valid content with unverified replacements. Rebuild derived indexes from authorized authoritative sources. Surface corruption rather than substituting unsupported data.

## 16. Ownership and Isolation
All artifact, checkpoint, log and backup access must pass applicable ownership and resource authorization checks. Enforce access even when physical storage is deduplicated or shared. Avoid exposing private paths, filenames or content through global listings and diagnostics. Treat stored document and media contents as untrusted data. Apply authorized retention and deletion policies to derived artifacts as well as originals.

## 17. Observability
Expose storage usage, reservation pressure, available capacity, snapshot growth, artifact transfer progress, integrity failures, retention activity and backup health. Use bounded metrics and authorized diagnostics. Alert before exhaustion where feasible. Storage failures must be visible to affected operations and must not silently invalidate required recovery guarantees.

## 18. Acceptance Tests
Test capacity reservation races, insufficient disk space, interrupted artifact writes, digest mismatch, duplicate content, unauthorized references, transfer resumption, database and filesystem publication interruption, orphan cleanup, retention conflicts, checkpoint creation failure, concurrent workspace writes, interrupted restoration, corrupt snapshots, reboot recovery, stable log offsets, backup consistency and validated restoration. Reproduce representative large-model and multimedia workloads in isolated test storage rather than risking the existing production workspace.

## 19. Implementation Sequence
Introduce persistent storage roots and capacity accounting first. Implement immutable artifact publication and reference ownership. Add bounded transfers and persistent execution logs. Improve checkpoint coverage, durability and restoration verification. Introduce reference-aware retention, backup manifests and storage inspection controls. Integrate resource reservations with the execution scheduler and evaluate behavior under realistic multimedia workloads.

## 20. Open Decisions
Finalize default storage locations, filesystem durability primitives, quota values, compression strategies, chunk sizes, snapshot coverage defaults, backup format and retention limits through platform-specific testing. Previous research storage exhaustion motivates these requirements but does not establish that the proposed mechanisms are already implemented or sufficient under every workload.
