# AgyBridge vNext — Protocol Contract

Status: Draft architecture contract

## 1. Protocol Principles
Use versioned, structured, explicitly framed messages. Distinguish model requests, authenticated transport metadata, execution responses, lifecycle events and delivery acknowledgements. Ordinary JSON examples, quoted tool requests and returned tool content must never be interpreted automatically as new executable requests.

## 2. Trust Boundaries
Model-generated messages express requested intent only. The authenticated runtime establishes client identity, conversation binding, session ownership and applicable permissions. Model-supplied identifiers must not establish authorization. Treat provider content and returned tool data as untrusted inputs.

## 3. Request Contract
A request contains protocol version, message type, unique request identifier, tool name, tool schema version, structured arguments and an optional idempotency identifier. Trusted transport context supplies the authenticated client, verified conversation binding and binding revision. Validate required fields, supported versions, argument types, size limits and tool-specific constraints before accepting execution.

## 4. Operation Acceptance
Resolve ownership and resource bindings; validate authorization; calculate a canonical request fingerprint; determine approval requirements; persist accepted intent; return a durable operation identifier. Duplicate requests with identical fingerprints may return the existing operation state. Reusing an idempotency identifier with different request semantics must produce an explicit conflict.

## 5. Response Contract
Responses include protocol version, request identifier, operation identifier where applicable, response classification, execution state, structured result, error information and evidence references. Distinguish accepted, queued, running, awaiting approval, completed, failed, cancelled, timed out and uncertain outcomes. A transport-level successful response does not prove successful operation execution.

## 6. Event Contract
Events carry durable event identifiers, ordered sequence values, event type, authorized ownership, operation association, timestamp, payload version and structured payload. Persist events before publication. Subscribers receive only authorized events. Maintain acknowledged cursors and support replay after reconnection. Detect gaps explicitly. A restart must not cause event identifiers to be reused.

## 7. Approval Contract
Approval requests bind to immutable operation fingerprints, resource constraints, policy revision, authorized principal and expiration. Approval consumption must be atomic where single-use semantics apply. Reject stale, modified, expired, revoked or unrelated approvals. Approval state must originate from trusted user interaction rather than model assertions.

## 8. Delivery Contract
Every result delivery has a stable delivery identifier, originating operation, owning session, intended conversation binding, binding revision and payload digest. Persist undelivered results in a durable outbox. Revalidate the recipient before attempting delivery. Never select an unrelated active tab as a fallback destination. Distinguish local transport acceptance, composer insertion, submission attempt and observable provider acknowledgement. Ambiguous submission enters reconciliation rather than automatic duplicate submission.

## 9. Attachment Contract
Represent attachments through authorized artifact references with media type, byte length, integrity digest and delivery purpose. Validate content and size before transfer. Select exactly one supported insertion strategy per attempt. Confirm provider acceptance where observable before reporting delivery success. Retain original artifact references independently of provider attachment state.

## 10. Error Model
Use stable machine-readable classifications for invalid request, unsupported version, unknown tool, invalid arguments, authorization denied, approval required, stale binding, idempotency conflict, insufficient resources, unavailable isolation, recovery-point failure, execution failure, timeout, cancellation, uncertain outcome, delivery failure and internal storage failure. Errors include safe diagnostic information and recovery guidance without exposing unauthorized data.

## 11. Transport and Compatibility
Support authenticated local HTTP and native stdio through transport adapters. Introduce the new protocol incrementally with explicit version negotiation and compatibility tests. Legacy interfaces must not provide an alternative route around authorization or ownership checks. Bound request size, response size, event queues and concurrent connections. Apply backpressure and explicit retry policies.

## 12. Acceptance Tests
Test malformed envelopes, ordinary JSON examples, nested tool-result content, duplicate messages, unsupported versions, oversized payloads, stale bindings, unauthorized requests, changed approval arguments, duplicate approval consumption, event replay, daemon restart, disconnected recipients, ambiguous submission, attachment duplication, simultaneous conversations and transport failure. Verify that accepted operations remain discoverable and private results cannot reach unrelated conversations.

## 13. Open Decisions
Finalize exact wire schemas, protocol version numbering, canonical serialization, identifier formats, transport negotiation and provider acknowledgement evidence during detailed implementation design. This document specifies required guarantees rather than existing implemented behavior.
