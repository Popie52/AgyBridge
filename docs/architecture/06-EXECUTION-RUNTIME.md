# AgyBridge vNext — Durable Execution Runtime

Status: Draft architecture specification

## 1. Purpose
Provide reliable, resource-aware, session-owned execution for ordinary tool calls, long-running workloads, autonomous workflows and optional delegated agents. Preserve supported existing tool capabilities while replacing volatile global execution state with durable operation records.

## 2. Operation Lifecycle
An operation progresses through RECEIVED, VALIDATED, AUTHORIZED, AWAITING_APPROVAL where required, ACCEPTED, QUEUED, PREPARING, RUNNING, VERIFYING and a terminal outcome. Terminal outcomes distinguish SUCCEEDED, FAILED, CANCELLED, TIMED_OUT and INTERRUPTED. Uncertain external effects enter RECONCILIATION_REQUIRED. Validate every transition and persist authoritative state. Never treat transport acceptance as execution success.

## 3. Durable Acceptance
Persist operation identity, owning session, originating conversation binding, immutable resource association, canonical request digest, authorization revision, execution requirements and idempotency identifier before acknowledging accepted work. Accepted operations remain discoverable after daemon restart. Reusing an idempotency identifier with different request semantics produces a conflict.

## 4. Scheduling
ResourceScheduler maintains shared capacity information and scoped reservations for CPU, memory, GPU, storage, network and concurrency. Admission decisions consider workload requirements, user priorities, fairness, active reservations and available capacity. Independent sessions may execute concurrently. Shared resource conflicts require coordination. Queue pressure and unavailable capacity produce explicit states rather than uncontrolled resource consumption.

## 5. Worker Supervision
Workers receive immutable operation context and restricted resource access. WorkerSupervisor tracks worker identity, execution attempt, process identity, deadlines, heartbeat, ownership and applicable isolation profile. Workers report evidence and outcomes through validated interfaces. They cannot independently change session ownership or expand their permissions. Worker isolation requirements must be checked before execution.

## 6. Process Lifecycle
Distinguish STARTING, RUNNING, TERMINATION_REQUESTED, TERMINATING, EXITED, TERMINATION_FAILED and UNKNOWN process states. Record exit code and terminating signal separately. A missing exit code is not successful completion. Foreground and background operations both support explicit deadlines. Track process-tree ownership and use platform-appropriate supervision. Persist stable process identity and execution association rather than depending exclusively on transient process handles.

## 7. Cancellation
Cancellation first persists authorized cancellation intent. Request graceful termination, wait within a bounded deadline and escalate where necessary. Confirm termination before reporting a cancelled terminal outcome or releasing associated resource reservations. Failed or uncertain termination remains visible. Reject unrelated process-control requests. Handle cancellation races with natural completion through validated state transitions.

## 8. Logs and Output
Store execution output in durable managed log segments with stable byte offsets. Preserve ordering metadata and identify output streams where supported. Apply bounded in-memory buffers, backpressure, rotation and retention. Large outputs become authorized artifact references. Explicitly report truncation or unavailable ranges. Output compaction must not invalidate pagination cursors. Treat process output as untrusted data.

## 9. Recovery Points
Operations requiring recoverability must establish and verify an appropriate recovery point before mutation. A failed mandatory recovery-point operation blocks execution. Snapshot coverage and exclusions must be explicit. Filesystem snapshots do not guarantee reversal of external side effects. Coordinate workspace writers during restoration and independently verify restored content.

## 10. Execution Attempts and Leases
An operation may have multiple execution attempts where retry is authorized and safe. Each attempt receives a unique identity and fencing token. Persist leases and heartbeats where necessary. Reject stale worker commits. Lease expiration alone does not prove the original worker has stopped; reconcile worker liveness before restarting operations that may conflict.

## 11. Restart Recovery
On startup, reconstruct operation state from durable records. Reconcile queued work, incomplete preparation, active processes, expired leases, interrupted verification and undelivered outcomes. Classify operations according to observable evidence. Automatically retry only operations whose retry semantics are known to be safe. Uncertain external effects require reconciliation or user review. Never silently discard accepted work.

## 12. Verification
Separate process exit, tool execution outcome and task completion. Successful exit is evidence of execution, not proof of the intended result. Use operation-specific verification such as file digests, expected output checks, regression tests, database observations and application state validation. Record the verification method, evidence and limitations. Failed verification must remain distinguishable from failed execution.

## 13. Workspace Coordination
Accepted operations retain immutable workspace bindings. Switching the session workspace cannot retarget running or queued operations. Coordinate conflicting writes across sessions and workers. Use resource-level locks, optimistic version checks or isolated worktrees according to operation semantics. Long-running read operations must declare applicable consistency requirements.

## 14. Result Publication
Persist execution outcome, evidence references and delivery outbox records consistently. Route results to the originating authorized conversation. A disconnected recipient leaves a durable pending delivery rather than causing fallback routing. Duplicate event publication must not create duplicate authoritative outcomes. Delivery reconciliation is separate from execution reconciliation.

## 15. Acceptance Tests
Test daemon termination during operation acceptance, worker startup, execution, verification and publication. Test background deadlines, graceful cancellation, forced termination, process-tree tracking, worker crashes, stale leases, duplicate requests, output rotation, resource exhaustion, workspace switching, parallel sessions, failed recovery points, interrupted restoration and ambiguous external effects. Confirm that state transitions and outcome claims match observable evidence.

## 16. Implementation Sequence
First introduce durable operation identity and state transitions. Then add worker supervision, process ownership and persistent logs. Introduce scheduling and reservations incrementally. Add operation-specific verification and recovery reconciliation. Migrate existing tools through validated adapters. Maintain regression coverage throughout.

## 17. Open Decisions
Finalize worker isolation technology by platform, process supervision strategy, resource accounting interfaces, scheduling fairness policy, retry classifications, log retention defaults and verification contracts during detailed implementation design. The guarantees in this specification are proposed requirements, not existing implemented capabilities.
