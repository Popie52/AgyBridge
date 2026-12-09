# AgyBridge vNext — Session Identity and Lifecycle

Status: Draft for architecture review
Dependencies: 00-PRODUCT-SPECIFICATION.md, 01-SYSTEM-ARCHITECTURE.md

## 1. Core Principle
A session is the durable unit of conversational continuity, ownership, private context and execution association. A provider conversation is an external interaction surface bound to a session. A browser tab is a transient connection, not durable identity. A project is an optional shared resource scope. An agent is an optional delegated execution identity, not a prerequisite for normal chat.

## 2. Identity Model
Use opaque, collision-resistant persistent identifiers for installation, principal, project, workspace, session, conversation binding, task, operation, agent, event and delivery. Persist identifiers before exposing accepted resources. Never reuse identifiers after workspace switches or process restarts. Provider-specific conversation identifiers are namespaced by provider and verified account/profile identity. Browser tab IDs and extension connection IDs are transient routing hints only. Model-provided identifiers do not establish identity or authorization.

## 3. Session Creation Modes
FRESH creates independent private context and task state with no automatic inheritance from another session. RESUME reconnects an authorized conversation to an existing session after identity and binding validation. FORK creates a new session from explicitly selected context evidence, with provenance linking the source checkpoint; pending operations, approvals and privileged capabilities are not automatically copied. PROJECT creates a new independent session associated with an authorized project and its explicitly shared resources. Standalone sessions are supported without a project or workspace.

## 4. Session Lifecycle
Session states are CREATED, ACTIVE, SUSPENDED, ARCHIVED and DELETED. Connection availability is tracked separately as ATTACHED, DETACHED or UNVERIFIED. Task and operation lifecycle are independent of session connection lifecycle. Closing a browser tab must not silently cancel or retarget accepted operations. Suspending a session prevents new autonomous execution; running work is handled according to an explicit continue, pause or cancel policy. Archiving prevents new execution until explicit restoration. Deletion revokes bindings and capabilities, resolves active work according to policy, and applies documented retention and deletion rules. Invalid state transitions are rejected and audited.

## 5. Conversation Binding
Bind a provider conversation using authenticated installation identity, provider identity, verified browser profile or account scope, stable provider conversation locator and binding revision. If a stable provider conversation identifier cannot be established, maintain an unverified provisional connection and withhold automatic privileged execution or private result delivery until confirmation. Repeated page observations must not create duplicate sessions. Navigation and account changes invalidate stale bindings. A provider conversation has at most one active session binding. A session may have multiple authorized historical bindings; simultaneous writable bindings require explicit coordination. Provider adapters must report uncertainty rather than infer an account or conversation identity from ambiguous DOM state.

## 6. Workspace and Project Binding
A session may be unbound or associated with an authorized workspace. A project may contain multiple authorized workspaces and multiple independent sessions. Workspace identity includes a canonical resource locator and applicable access policy. Workspace selection creates a versioned binding revision. An accepted operation captures immutable workspace identity and binding revision; changing the selected workspace cannot retarget that operation. Running operations remain associated with their original resources. Shared workspace writes require resource-level coordination regardless of session ownership. Workspace access does not grant access to another session's conversation history.

## 7. Session-Scoped State
Execution mode, private memory, context budget, task lists, pending approvals, operation associations, provider delivery cursors, browser execution contexts and user-facing preferences are scoped to their owning session or explicitly authorized resource. Cache keys include the appropriate ownership and resource version dimensions. Shared daemon configuration and resource capacity are infrastructure state, not shared conversational state. No module may use an implicit globally current session or workspace to resolve an accepted operation.

## 8. Access and Sharing
Deny unauthorized cross-session reads and writes. Define task-local, session-private, project-shared and explicitly approved global knowledge scopes. Project membership does not automatically expose private session transcripts or raw evidence. Publishing selected session knowledge into a shared scope is an explicit authorized operation with provenance. Cross-scope access checks occur before retrieval and before delivery. Permission revocation applies to subsequent reads, context construction and execution. Forking and provider transfer cannot expand the recipient's privileges.

## 9. Cross-Provider Continuity
An authorized session may continue through a different provider conversation using a portable context packet derived from permitted memory, task state, selected evidence and relevant instructions. Preserve source references, uncertainty, outstanding tasks and operation ownership. Context reconstruction must fit provider-supported limits and must not claim to restore unavailable hidden reasoning or bypass provider restrictions. Transfer is explicit; do not silently upload private transcripts or artifacts to a new provider. Maintain provider-specific delivery bindings and prevent stale connections from receiving future private results.

## 10. Parallel Execution
Independent sessions may execute simultaneously within resource budgets. Session-level execution policy controls allowed autonomy and concurrency. Workspace coordination prevents conflicting modifications to shared resources. Separate conversation connections must not share pending result queues, approval decisions, mutable task lists or provider submission state. Shared compute resources are scheduled centrally without exposing private context. Optional agents operate under delegated task ownership and restricted capabilities; agents do not create new privileges or automatically access sibling session memory.

## 11. Reconnection and Recovery
Persist session records, conversation bindings, binding revisions, task ownership and authorized operation references transactionally. After daemon restart, reconstruct authoritative state from durable records rather than browser memory. Revalidate provider identity before resuming delivery. Store undelivered results in a durable outbox associated with the originating authorized session and conversation binding. Rebinding a delivery requires an explicit authorized decision. Never use an active tab or most recently observed conversation as an automatic fallback recipient.

## 12. Mandatory Acceptance Tests
Test fresh session isolation, explicit resume, fork independence, project sharing restrictions, parallel sessions in separate tabs, same-session reconnect, cross-provider transfer with consent, account changes, URL navigation, duplicate page observations, stale binding revisions, daemon restart, extension restart, workspace switch during active execution, permission revocation, archived sessions, deletion retention and unauthorized cross-session access. Include concurrency tests for simultaneous binding attempts and delivery routing. Test ordinary chat without agents or workspace bindings. No cross-session data leakage or unauthorized delivery is acceptable in the test suite.

## 13. Open Design Decisions
Exact identifier format, provider identity evidence contracts, authentication enrollment, database schema, session retention defaults, simultaneous writable binding policy and provider-specific conversation creation support remain subject to detailed design and compatibility validation. The session architecture defines required behavior, not a claim that these capabilities are already implemented.
