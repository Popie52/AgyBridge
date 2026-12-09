# Architecture Contract Consistency Review

Date: 2026-12-09
Status: Foundational contract review completed; detailed design pending.

## Reviewed contracts
02-SESSION-IDENTITY.md
04-PROTOCOL-CONTRACT.md
06-EXECUTION-RUNTIME.md

## Findings
The three contracts consistently require durable session ownership, immutable operation resource bindings, scoped authorization, explicit lifecycle transitions, persistent operation state and independent result delivery. Browser tabs are transient connections and must not establish authoritative identity.

## Required transactional boundaries
1. Persist accepted operation intent and acceptance event before acknowledgement.
2. Bind approval to immutable request semantics, resource scope, principal, policy revision and expiry. Consume single-use approval atomically with its authorized transition.
3. Persist verified execution outcome, evidence references, lifecycle event and result outbox consistently.
4. Persist delivery attempt and acknowledgement state independently of execution outcome. Ambiguous provider submission requires reconciliation.

## Runtime invariants
RUN-01: Accepted operations retain immutable session and workspace associations.
RUN-02: Worker leases cannot expand privileges.
RUN-03: Stale fencing tokens cannot commit authoritative outcomes.
RUN-04: Cancellation requires confirmed process termination.
RUN-05: Mandatory recovery-point failure prevents mutation.
RUN-06: Uncertain external effects cannot trigger blind retries.
RUN-07: Execution success and result delivery are separate states.
RUN-08: Log pagination remains stable across rotation and compaction.
RUN-09: Accepted operations remain discoverable after restart.
RUN-10: Resource reservations remain active until safe release is established.

## Proposed detailed design decisions
- UUIDv7 persistent identifiers with uniqueness constraints; identifiers do not confer authority.
- Versioned canonical request representation and SHA-256 fingerprints.
- SQLite WAL with explicit transactional boundaries and foreign-key enforcement.
- Scoped authorization and ownership relationships.
- Optimistic revisions and fencing tokens.
- Durable monotonic event sequences and transactional result outbox.
- Supervised worker processes and verified platform isolation capabilities.
- Versioned database migrations with recovery validation.
- Explicit checkpoint coverage manifests and independently verified restoration.

## Unresolved design questions
Provider identity evidence, enrollment, retention defaults, canonical serialization rules, complete logical and physical database schemas, platform process isolation, retry classifications, resource accounting, scheduling fairness and acknowledgement evidence remain subject to detailed design and verification.

## Blockers
03-DATA-MODEL.md and 05-SECURITY-THREAT-MODEL.md remain outstanding. Previous data-model write was denied by the existing security policy. Preserve that policy and use an explicitly authorized document workflow. Historical checkpoint recovery is only partially verified; full object integrity remains pending.

## Conclusion
Foundational contracts are broadly consistent. This review does not establish implementation correctness, production readiness or complete recovery capability.
