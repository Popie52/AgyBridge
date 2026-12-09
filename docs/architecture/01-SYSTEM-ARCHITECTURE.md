# AgyBridge vNext — System Architecture

Status: Draft for architecture review
Dependency: 00-PRODUCT-SPECIFICATION.md

## 1. Architecture Decision
Adopt a session-first modular monolith with isolated execution workers. Retain the existing Node.js runtime initially and incrementally introduce TypeScript modules. Avoid unnecessary language rewrites, distributed services and infrastructure dependencies. Architectural boundaries are logical ownership boundaries, not mandatory process boundaries.

## 2. Interaction Plane
Provider adapters own conversation discovery, message observation, strict tool-envelope extraction, attachment delivery and submission acknowledgement. Chrome and Firefox share a common adapter core. Provider-specific behavior is isolated behind capability-aware interfaces. Native MCP clients use an independent transport adapter. Normal chat remains supported without mandatory autonomous execution or agent roles.

## 3. Control Plane
SessionManager owns durable session identity and lifecycle. ConversationManager owns verified provider/account-profile/conversation bindings. ProjectManager owns authorized workspace associations and explicit shared project resources. CapabilityEngine validates operation-specific access using trusted runtime identity. ApprovalManager owns immutable, expiring approval records bound to exact operation fingerprints. OperationLedger records accepted intent, execution transitions and outcomes. No module relies on a globally active conversation, workspace or execution mode.

## 4. Execution Plane
ExecutionRuntime coordinates validation, authorization, durable operation registration, scheduling, execution, verification and result publication. ResourceScheduler admits work according to CPU, memory, GPU, disk, time and concurrency budgets. WorkerSupervisor owns isolated execution environments and process-tree lifecycle. ToolRegistry provides versioned schemas and capability declarations for the existing 52 tools and future tools. VerificationEngine distinguishes execution success from verified task completion. RecoveryManager reconciles interrupted and uncertain operations without blindly repeating external side effects.

## 5. Intelligence Plane
ContextEngine constructs task-relevant context using explicit scope, provenance, token budgets and retrieval policies. MemoryEngine stores episodic, semantic, procedural, decision, failure and execution knowledge with evidence and freshness metadata. Knowledge relationships may initially be represented using relational tables. SkillRegistry manages versioned procedures, required capabilities and validation. PlanningEngine supports optional goal decomposition, revision, stopping conditions and progress checks. AgentCoordinator is optional and may delegate work only through the same session, policy and execution contracts used by ordinary conversations.

## 6. Data Plane
Use SQLite as the initial authoritative transactional state store, subject to runtime compatibility verification. WAL mode and durability settings must be explicit and tested. Use FTS5 for lexical retrieval and optional local embeddings for semantic retrieval. Store large artifacts in a content-addressed filesystem with atomic publication, checksums, retention and quota policies. Use improved Git-based snapshots for appropriate source files rather than indiscriminately snapshotting binary data. Maintain persistent operation records, event journals, delivery outboxes and audit evidence. Cache entries are disposable derivatives, never authoritative state.

## 7. Operations Plane
Provide structured logging, correlation identifiers, metrics, tracing, health reporting, configuration validation, backup, restoration, migration and rollback. OpenTelemetry integration is proposed, with local operation possible without an external telemetry backend. Logs and diagnostics must obey session access controls and sensitive-data handling policies.

## 8. Dependency Rules
Interaction adapters call application services, not database internals. Application services enforce identity and authorization before accessing protected resources. Execution workers receive immutable operation context and scoped resource capabilities. Workers cannot directly alter session ownership or approval state. Intelligence modules access memory through scoped retrieval interfaces. Storage implementations do not depend on browser adapters. Domain state transitions are validated centrally. Cross-module dependencies must remain explicit and testable.

## 9. Canonical Operation Lifecycle
Observe request; validate strict envelope; bind trusted conversation identity; validate schema; authorize capability and resources; obtain required approval; persist accepted intent; schedule; prepare required recovery point; execute within permitted isolation; collect evidence; verify outcome; persist result and delivery event transactionally where applicable; route to the originating authorized conversation; record delivery acknowledgement. Uncertain outcomes enter reconciliation. Accepted work must not silently disappear.

## 10. Concurrency Model
Independent sessions may execute concurrently within resource budgets. Shared workspace writes require explicit coordination and conflict detection. Read-only operations may execute concurrently where safe. Browser contexts, process ownership, pending approvals, execution mode, task lists and delivery cursors are scoped rather than global. Workspace changes bind a new session revision and cannot retarget an already accepted operation. Optional agents inherit restricted capabilities and cannot automatically escalate permissions.

## 11. Failure Model
Account for daemon crashes, extension restarts, provider navigation, disconnected tabs, worker failure, partial filesystem mutation, failed checkpoint creation, disk exhaustion, ambiguous external effects, duplicate messages and stale memory. Persist intent before side effects. Use durable operation state, stable identifiers, fencing where applicable, recoverable delivery and explicit uncertain outcomes. Exactly-once external effects are not assumed.

## 12. Security Boundaries
Treat model-generated requests, web content, file contents and tool outputs as untrusted data. Trusted identity originates from authenticated runtime bindings, not model-provided identifiers. Validate access at resource boundaries. Require explicit user authorization for sensitive capabilities. Fail closed when mandatory isolation, authorization or recovery guarantees cannot be established. Never silently route private results to another conversation.

## 13. Compatibility and Migration
Preserve supported existing tools and native HTTP/stdio interfaces through compatibility adapters. Introduce new durable modules behind tested interfaces. Migrate one subsystem at a time with feature flags, isolated regression testing and rollback. Existing global-state paths must not remain an alternative authorization route in the new runtime. Live provider compatibility and platform-specific sandbox support require independent verification.

## 14. Architecture Acceptance
Every operation has explicit ownership, authorization, lifecycle and result provenance. Independent conversations do not interfere through shared mutable state. Restart recovery and duplicate delivery handling are tested. Storage failures are visible. Resource limits are enforced. Existing supported behavior remains available except documented intentional security changes. Detailed schemas, threat models, provider contracts and release thresholds are defined in subsequent architecture specifications.
