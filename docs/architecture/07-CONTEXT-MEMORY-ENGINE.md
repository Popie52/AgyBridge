# AgyBridge vNext — Context and Memory Intelligence Engine

Status: Draft architecture specification

## 1. Purpose
Provide persistent, scoped, evidence-aware knowledge and task continuity across authorized conversations. Reduce repeated analysis, unnecessary context consumption and loss of important decisions. Do not assume unlimited provider context or perfect recall.

## 2. Memory Hierarchy
L0 working context contains immediate conversational and execution state. L1 task memory contains objectives, progress, blockers and task evidence. L2 session memory contains private conversation knowledge and decisions. L3 project knowledge contains explicitly shared project resources. L4 approved global knowledge contains reusable preferences, procedures and facts. L5 raw evidence contains original files, transcripts, logs, media and source references. Storage hierarchy and access scope are independent dimensions. Raw evidence may belong to a private task, session or explicitly shared project.

## 3. Memory Types
Support episodic, semantic, procedural, decision, failure, execution, artifact, preference and constraint memory. Define type-specific extraction, validation, retrieval, retention and correction policies. Preserve meaningful progress rather than indiscriminately retaining repetitive conversational content.

## 4. Memory Record Contract
Each memory record contains stable identity, owner, scope, type, normalized content, source references, source digest, creation time, observation time, revision, confidence classification, verification state, freshness state and applicable retention policy. Distinguish directly verified observations, user statements, source-derived facts, model inferences and proposed decisions. A confidence estimate does not establish factual correctness. Memory records must not grant new permissions.

## 5. Memory Ingestion
Extract durable candidate knowledge from authorized conversation events, tool results, files and task outcomes. Normalize content, identify relevant entities, attach source evidence and detect duplicates or conflicting records. Apply type-specific acceptance rules before publication. Do not automatically promote speculative reasoning or unverified execution claims to established facts. Record evidence limitations and unresolved questions. Preserve original evidence when permitted by retention policy.

## 6. Scope and Sharing
Enforce task-local, session-private, project-shared and explicitly approved global visibility. Determine authorized scopes before performing retrieval. Project membership does not automatically expose private conversation history. Publishing selected information into a wider scope requires explicit authorization and provenance. Optional agents receive only delegated context and permissions. Apply access checks again when constructing and delivering context packets.

## 7. Retrieval Architecture
Use metadata filtering, lexical search and optional semantic retrieval. Begin with SQLite FTS5 and structured metadata queries. Introduce local embedding models only after measuring retrieval quality and resource costs. Restrict candidate retrieval to authorized scopes. Rank candidates using task relevance, evidence quality, freshness, explicit importance and relationship to current entities. Provide deterministic fallback retrieval when semantic indexing is unavailable.

## 8. Context Assembly
Construct provider-ready context packets from required instructions, current task state, relevant recent messages, selected memory, execution evidence and unresolved constraints. Deduplicate repeated information, preserve source references and identify uncertainty. Allocate context budgets dynamically according to provider capabilities, task complexity and response reserve. Use provider-specific token estimates where available. Do not silently exceed known limits or claim that local memory removes provider context limitations.

## 9. Context Compaction
Maintain versioned summaries and structured task checkpoints. Preserve decisions, constraints, completed actions, failed approaches, relevant evidence and remaining work. Compaction must not silently replace raw evidence with unsupported summaries. Keep traceable relationships between summaries and source records. Evaluate whether repeated compaction introduces omissions or factual drift. Preserve critical instructions within applicable authorized context.

## 10. Knowledge Relationships
Represent relationships between entities, decisions, artifacts, tasks, failures and procedures using evidence-linked records. Begin with relational storage and targeted graph traversal implemented through bounded queries. Do not introduce a separate graph database without demonstrated need. Distinguish observed relationships from inferred associations. Limit traversal depth, retrieval cost and cross-scope exposure.

## 11. Freshness and Invalidation
Associate memory and derived indexes with source revisions and observation times. Detect changed files, superseded decisions, outdated task state and stale provider capabilities. Revalidate volatile claims when relevant to execution. Mark historical observations as historical rather than deleting useful provenance automatically. Invalidate affected summaries, retrieval indexes and context packets when their authoritative sources change or access is revoked.

## 12. Conflict Resolution and Correction
When evidence conflicts, preserve competing claims and their source quality until an authorized resolution is established. Prefer verified current evidence over stale inference where appropriate. User corrections update applicable memory with recorded provenance. Do not silently combine incompatible decisions. Make significant uncertainty visible to the consuming task or conversation.

## 13. Session Continuity
Persist authorized task checkpoints containing objective, constraints, decisions, completed work, evidence references, active operations, blockers and next actions. Resume reconstructs relevant state rather than replaying every historical message. Forking copies only explicitly selected context. Cross-provider transfer requires authorized destination binding and a deliberate context packet. Do not transfer private evidence beyond the approved scope.

## 14. Procedural Learning
Convert validated successful workflows into candidate reusable procedures. Record required inputs, dependencies, permitted capabilities, verification methods, failure modes and recovery guidance. Require validation before promoting procedures into reusable skills. Failed workflows contribute diagnostic knowledge rather than automatically becoming recommended procedures. Prevent automatic permission expansion through learned content.

## 15. Feedback and Evaluation
Measure retrieval relevance, critical-fact recall, unsupported-memory assertions, context compression fidelity, duplicate-analysis frequency, context construction latency, resource cost and cross-scope isolation. Track evidence quality rather than rewarding retrieval volume. Use curated tasks with expected supporting evidence and known misleading alternatives. Evaluate correction propagation and stale-information detection.

## 16. Retention and User Control
Provide inspection, correction, export, sharing and deletion controls for persistent memory. Revoked information must become inaccessible through subsequent retrieval. Apply retention rules to raw evidence and derived records. Track deletion propagation and applicable backup expiry. Do not promise complete physical removal before storage cleanup and retained-copy requirements are satisfied.

## 17. Failure Handling
If semantic indexing fails, fall back to authorized lexical and structured retrieval. If source evidence is unavailable, explicitly report the limitation. If context cannot fit the provider budget, prioritize mandatory constraints and critical evidence, then compact or omit lower-priority material with a recorded selection manifest. Never substitute unrelated private memory for missing task information.

## 18. Acceptance Tests
Test task recall after restart, independent session isolation, project sharing, fresh sessions, explicit resume, fork independence, cross-provider continuation, duplicate memory extraction, contradictory evidence, stale source invalidation, permission revocation, deletion propagation, semantic retrieval failure, compaction fidelity, context budget enforcement and adversarial content in source files. Include tests where plausible but incorrect memories compete with verified evidence.

## 19. Proposed Evaluation Gates
Zero unauthorized cross-scope disclosures in the acceptance suite. Target at least 95 percent critical-fact retrieval recall and below 1 percent unsupported-memory assertions on a curated representative evaluation corpus. These are provisional engineering targets requiring defined measurement methods and sufficient sample sizes, not guarantees about all future tasks. Establish latency and resource targets through benchmarks on representative local hardware.

## 20. Implementation Sequence
First implement persistent task state and evidence references. Add scoped lexical retrieval and structured memory. Introduce context construction, compaction and correction handling. Evaluate retrieval quality before adding semantic indexing. Introduce evidence-linked relationships and validated procedural learning incrementally. Optional planning and agent orchestration consume the same scoped context interfaces.

## 21. Open Decisions
Finalize extraction models, embedding models, token estimation, ranking algorithms, confidence representation, memory retention defaults, evaluation corpus, latency targets and user-facing memory controls through detailed design and measured experiments. This document defines proposed architectural requirements, not existing implemented capabilities.
