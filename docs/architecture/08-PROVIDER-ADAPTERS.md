# AgyBridge vNext — Provider Adapter Architecture

Status: Draft architecture specification

## 1. Purpose
Provide reliable integration with supported web-based AI conversations while keeping provider-specific browser behavior separate from session ownership, authorization, execution and persistent memory. Preserve normal conversation, optional autonomous execution and independent parallel conversations.

## 2. Existing Integration Targets
ChatGPT, Claude, Gemini, AI Studio, DeepSeek, Grok, Perplexity and Qwen are existing documented integration targets. Chrome and Firefox are existing extension targets. Documentation does not prove current live compatibility. Each provider and browser combination requires independent validation.

## 3. Adapter Boundaries
Implement a shared adapter interface with provider-specific implementations. Proposed responsibilities include conversation detection, account-scope verification where observable, message observation, generation-state detection, strict tool-request extraction, composer discovery, attachment handling, submission, acknowledgement, navigation detection and health reporting. Provider adapters do not own authorization decisions or authoritative operation state.

## 4. Conversation Identity
Resolve provider conversation identity using stable provider-supported locators and verified runtime binding evidence. Browser tab identifiers and active-tab state are transient routing information. Detect navigation, account changes and replaced composer instances. Unverified or ambiguous conversation identity must prevent automatic privileged execution and private delivery. Do not infer identity from visual similarity or message text alone.

## 5. Conversation Creation
Support fresh, resume, fork and project-associated session creation through explicit user selection or validated fresh-conversation detection. Use provider-supported navigation or creation mechanisms where available. New conversations must not automatically inherit another session's private memory, approvals or pending work. If automatic creation is unavailable, provide a manual creation and verified binding workflow.

## 6. Message Observation
Observe relevant conversation containers using provider-specific selectors and structural evidence. Distinguish user messages, assistant messages, tool results and quoted examples. Use stable message identity where available. Handle streaming, virtualized history, replaced DOM nodes and repeated observations. Do not rely exclusively on generic markdown containers or page-wide text scans.

## 7. Strict Tool Request Extraction
Accept only explicitly framed requests from eligible assistant messages according to negotiated protocol rules. Validate complete message structure and supported schema versions. Ordinary JSON, quoted examples, nested result content and untrusted page data must not trigger execution. Do not repair malformed executable requests into potentially different operations. Persist accepted request identity and use canonical fingerprints for deduplication.

## 8. Generation State
Track generation state as observable provider evidence rather than relying solely on fixed delays. Distinguish generating, complete, interrupted and unknown states. Process executable requests only when applicable completeness and stability conditions are established. Unknown generation state requires a conservative fallback or manual confirmation.

## 9. Delivery Lifecycle
Use durable delivery records owned by the originating session and conversation binding. Before insertion, verify the intended provider, conversation identity, binding revision and composer instance. Distinguish delivery preparation, composer insertion, submission attempted, provider acknowledgement, failed and uncertain outcomes. Preserve pending deliveries across extension restarts and disconnected tabs. Never route results to a different conversation merely because it is active.

## 10. Attachment Strategy
Negotiate supported attachment capabilities for each provider. Select one insertion mechanism per attempt instead of independently triggering multiple browser input mechanisms. Validate authorized artifact metadata, size and integrity. Observe attachment acceptance before submitting the associated message where possible. Preserve artifact references and delivery state if transfer fails. Avoid duplicate attachment insertion. Provider limits must be respected.

## 11. Submission Reconciliation
A successful browser message dispatch is not proof of provider submission. Collect observable evidence such as a newly accepted user message, provider message identity or an equivalent supported acknowledgement. If submission is ambiguous, inspect the intended conversation before retrying. When reliable reconciliation is unavailable, expose the uncertain outcome and request explicit resolution rather than automatically duplicating the message.

## 12. Parallel Conversations
Maintain isolated per-conversation observation state, pending deliveries, deduplication state, submission locks and connection health. Independent conversations may operate concurrently. Same-conversation submission attempts require coordination. Tab navigation invalidates stale connection handles without retargeting accepted operations. Shared extension infrastructure must not expose private results between sessions.

## 13. Context Continuation
Resume sessions through authorized context reconstruction using the persistent context engine. Provider adapters report supported input and attachment constraints where known. Context packets include relevant task state and evidence rather than automatically replaying all prior messages. Cross-provider continuation requires explicit authorization for transferred content. Respect provider context windows, usage limits and applicable platform restrictions.

## 14. Capability Registry
Record provider adapter version, supported browser environments, conversation identity support, generation-state evidence, message identity support, composer insertion capability, attachment capability, acknowledgement capability and conversation creation capability. Represent unsupported or unverified capabilities explicitly. Disable affected automation when required capabilities are unavailable. Do not assume identical behavior across providers.

## 15. Extension Architecture
Separate content observation, provider adapters, trusted background routing, user-facing controls and daemon transport. Keep persistent authoritative state in the daemon. Extension-local storage contains recoverable connection and preference information only where appropriate. Handle browser service-worker suspension and restart. Use a shared extension core with browser-specific compatibility wrappers. Restrict extension permissions to justified requirements.

## 16. User Controls
Provide clear controls for normal chat, session connection, fresh session creation, resume, fork, workspace selection, execution mode, pending approvals, running operations, delivery health and pause or cancellation. Scope controls to the selected session. Global emergency controls must be explicit and distinguishable from session-local controls. Do not force ordinary conversations into agent roles.

## 17. Failure Handling
Treat provider interface changes, disconnected tabs, unavailable composers, interrupted generation, attachment failures, rejected submissions, ambiguous identity, exhausted usage allowance and transport errors as explicit failure states. Preserve durable work and results locally. Pause affected automation safely. Do not attempt to circumvent provider restrictions. Other independent sessions should remain operational where resources permit.

## 18. Acceptance Tests
Build provider-specific sanitized DOM fixtures and browser integration tests. Test repeated message observations, incomplete streaming, ordinary JSON, quoted requests, nested result data, duplicate messages, simultaneous chats, tab switching, new conversations, account changes, extension restart, disconnected recipients, stale bindings, attachment rejection, duplicate attachment prevention and ambiguous submission. Test Chrome and Firefox behavior independently. Verify live provider compatibility only through authorized interactions.

## 19. Implementation Sequence
Introduce shared adapter contracts and strict request parsing first. Replace global delivery routing with durable conversation-bound delivery. Implement one reference provider adapter with comprehensive fixtures. Migrate remaining providers incrementally. Add attachment acknowledgement, navigation recovery and provider capability reporting. Keep unsupported automation disabled until relevant acceptance tests pass.

## 20. Open Decisions
Finalize exact provider identity evidence, browser-specific APIs, adapter capability schemas, acknowledgement mechanisms, supported conversation-creation workflows and compatibility test matrix through implementation-level validation. This document specifies desired behavior rather than established current provider support.
