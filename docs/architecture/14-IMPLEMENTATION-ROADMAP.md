# AgyBridge vNext — Implementation Roadmap

Status: Draft milestone plan

## Engineering strategy
Incrementally modernize the existing Node.js runtime into a session-first modular architecture. Preserve supported capabilities, normal chat, independent parallel conversations and optional agent orchestration. Integrate testing, security, observability and migration validation throughout development.

## M0 — Architecture and baseline
Complete architecture contracts, consolidate audit findings and resolve outstanding documentation blockers through authorized review. Preserve the existing regression baseline of three passing top-level tests. Finalize identity, persistence, authorization, protocol and execution contracts before dependent implementation.

## M1 — Isolated development foundation
Establish an independent development source tree, reproducible dependencies, typed module boundaries, disposable test workspaces and separate runtime storage. Inventory original recovery resources and verify backup restoration. Preserve the working daemon, browser extensions and research workspace. Exit gate: reproducible setup, passing baseline tests and verified recovery baseline.

## M2 — Persistent identity and state
Implement durable installation, principal, session, conversation and workspace identities. Introduce minimal SQLite migrations, ownership constraints, versioned bindings, operation records, canonical fingerprints, idempotency handling, durable events and a transactional delivery outbox. Exit gate: restart persistence, concurrent binding correctness, ownership isolation and transactional publication tests pass.

## M3 — Secure execution and recovery
Implement capability authorization, immutable approval binding, schema validation, trusted operation context and platform-appropriate isolation. Migrate existing tools incrementally. Introduce worker supervision, process ownership, deadlines, verified cancellation, persistent output, resource admission, recovery-point validation and uncertain-outcome reconciliation. Exit gate: authorization, isolation, cancellation, crash recovery and representative tool regression tests pass.

## M4 — Context and memory
Implement persistent task state, evidence references, scoped memory ingestion, lexical retrieval, context assembly, correction, freshness validation and compaction. Evaluate retrieval quality before adding optional embeddings or complex relationship traversal. Exit gate: authorized retrieval, restart continuity, correction propagation, context budget compliance and defined memory evaluation targets pass.

## M5 — Provider adapters and parallel conversations
Introduce shared adapter contracts and strict executable-message framing. Implement one reference provider with verified conversation identity, independent observation state, durable delivery and observable acknowledgement. Support fresh, resume, fork and project-associated sessions. Migrate remaining provider targets incrementally. Validate Chrome and Firefox independently. Exit gate: routing, duplicate prevention, attachment handling, navigation recovery, restart recovery and parallel-session tests pass.

## M6 — Multimodal intelligence
Implement managed artifact ingestion, integrity verification, resumable transfers, deterministic media extraction and persistent analysis manifests. Add versioned image, video, audio and document pipelines. Integrate resource-aware local compute, model registry and authorized external backends. Publish verified findings through scoped memory interfaces. Exit gate: interrupted batch recovery, cache correctness, temporal alignment, resource constraints and representative media evaluations pass.

## M7 — Optional autonomous orchestration
Introduce structured goals, versioned plans, success criteria, progress monitoring, stopping conditions and validated reusable skills. Establish reliable single-session autonomy before optional delegation. Restrict delegated capabilities and context. Compare collaborative execution against direct execution. Exit gate: task completion, bounded execution, isolation, cancellation propagation and evidence aggregation tests pass.

## M8 — Production hardening and release
Complete supported-tool migration, provider compatibility validation, fault injection, performance benchmarks, representative soak testing, backup restoration and rollback exercises. Reconcile historical checkpoints and active work before cutover. Produce versioned release evidence. Exit gate: mandatory release requirements satisfied, critical defects resolved and rollback demonstrated. Production activation requires a separate controlled deployment decision.

## Repository organization
Use daemon and extension application entry points with logical modules for contracts, identity, authorization, execution, persistence, events, storage, context, memory, providers, multimodal processing and orchestration. Maintain tests, fixtures, documentation and development scripts. Introduce packages only when justified by implementation needs. Avoid speculative empty scaffolding and unnecessary distributed infrastructure.

## Work item contract
Every work item identifies its objective, prerequisites, affected modules, architecture references, applicable invariants, validation tests, rollback considerations, evidence and limitations. Distinguish planned, implemented, tested and production-enabled capabilities. Completion requires observable evidence.

## Priority rules
P0 protects identity, authorization, durability, isolation, recovery and correct result routing. P1 improves reliability, intelligence quality, storage and compatibility. P2 introduces optional capabilities and optimizations. Advanced intelligence must not delay foundational correctness.

## Progress tracking
Maintain a durable milestone register containing verified deliverables, blockers, decisions, test evidence and exact next actions. Track meaningful engineering outcomes rather than tool-call volume. Review milestone gates before proceeding to dependent work.

## Immediate next actions
Complete consolidated audit findings. Resolve outstanding data-model and security-documentation blockers through authorized review. Verify original checkpoint preservation and establish the isolated development baseline. Validate runtime technology choices before implementing durable identity and operation contracts.

## Limitations
This roadmap specifies dependency ordering rather than guaranteed delivery dates. Technology choices and implementation effort depend on measured results and platform constraints. The outstanding architecture documents and verified recovery baseline remain prerequisites for critical implementation. Production application code remains unchanged.
