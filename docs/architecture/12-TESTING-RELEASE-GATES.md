# AgyBridge vNext — Testing, Evaluation and Production Release Gates

Status: Draft architecture specification

## 1. Purpose
Establish reproducible evidence of correctness, security, isolation, durability, compatibility, recovery, intelligence quality and resource efficiency. Production readiness must be determined through verified acceptance criteria rather than successful demonstrations or architectural claims.

## 2. Existing Baseline
The existing daemon regression suite passed all three top-level tests in an isolated environment using the installed policy configuration. Coverage includes syntax, browser extension manifest and parity checks, daemon integration behavior and stdio tool discovery. This baseline does not establish exhaustive coverage of all tools, security boundaries or live provider behavior. Preserve supported behavior while documenting intentional security-related changes.

## 3. Test Architecture
Maintain unit tests, property-based tests, schema validation tests, module contract tests, database integration tests, provider fixtures, end-to-end workflows, security regression tests, fault-injection tests, performance benchmarks and controlled live compatibility validation. Each test must identify the behavior or invariant being evaluated. Prefer deterministic fixtures and reproducible test environments.

## 4. Test Environment Isolation
Use disposable workspaces, isolated database and artifact roots, synthetic input data, dedicated process identities and temporary network services. Tests must not operate on the active user workspace or alter its security configuration. Separate baseline testing from destructive fault injection. Record runtime versions, configuration, platform and relevant environment dependencies.

## 5. Identity and Isolation Tests
Test fresh sessions, authorized resume, fork independence, project sharing, simultaneous conversations, account changes, stale bindings, workspace revisions, session archiving and permission revocation. Attempt unauthorized access using synthetic resources. Verify isolation of memory, logs, artifacts, operations, approvals, task state and deliveries. Include concurrent requests and daemon or extension restarts.

## 6. Protocol Tests
Test strict envelope framing, ordinary JSON examples, quoted requests, malformed messages, incomplete streaming, invalid arguments, unsupported protocol versions, oversized payloads, duplicate requests, idempotency conflicts and nested untrusted tool results. Validate that malformed or ambiguous messages cannot silently become different executable operations.

## 7. Authorization Tests
Test default-deny behavior, operation-specific capabilities, resource ownership, scoped permissions, immutable approval binding, expiration, revocation, approval replay and concurrent approval consumption. Validate authorization across all supported entry points. Verify that unsupported isolation profiles do not silently downgrade execution. Test false positives in structured operation validation using harmless synthetic inputs.

## 8. Execution Runtime Tests
Test durable acceptance, queue transitions, worker startup, process ownership, execution deadlines, background timeouts, cancellation, termination escalation, worker leases, stale fencing tokens, concurrent workspace access, resource reservations and verification outcomes. Distinguish process exit from successful task completion. Validate that uncertain external effects are not blindly repeated.

## 9. Fault Injection
Introduce controlled interruption at operation acceptance, preparation, process startup, active execution, result persistence, event publication, artifact publication and provider delivery. Test daemon termination, worker crashes, extension restart, interrupted transfers, storage exhaustion, unavailable isolation, network disconnection and stale execution leases. Use isolated environments and bounded test workloads. Verify observable recovery behavior after every injected failure.

## 10. Storage and Recovery Tests
Test capacity reservation races, incomplete writes, integrity mismatches, orphaned artifacts, reference-aware retention, stable log offsets, failed checkpoints, concurrent workspace writers, interrupted restoration and database recovery. Validate consistent backups and isolated restoration. Verify snapshot coverage explicitly. Include representative large-model and multimedia storage workloads without risking production research files.

## 11. Event and Delivery Tests
Test event persistence, ordered replay, cursor recovery, duplicate notifications, slow subscribers, disconnected recipients, simultaneous conversations and stale conversation bindings. Verify that results always retain their intended destination. Test extension service-worker restart, repeated composer observations, attachment rejection, duplicate insertion prevention and ambiguous submission reconciliation. Distinguish local message dispatch from observable provider submission.

## 12. Provider Compatibility Tests
Maintain provider-specific sanitized fixtures and a browser compatibility matrix. Test supported Chrome and Firefox environments independently. Validate conversation identity, message observation, generation state, request extraction, composer insertion, attachment handling, submission acknowledgement and navigation recovery. Mark unsupported or unverified capabilities explicitly. Live validation must use authorized interactions and respect applicable provider restrictions.

## 13. Memory Evaluation
Build a curated representative corpus containing task histories, project facts, decisions, contradictory evidence, stale information, failed approaches and unrelated private records. Measure critical-fact retrieval recall, retrieval relevance, unsupported assertions, provenance accuracy, correction propagation, compaction fidelity and context budget compliance. Evaluate authorized lexical retrieval before introducing semantic retrieval. Test that private information is excluded from unauthorized candidate retrieval and delivery.

## 14. Multimodal Evaluation
Evaluate metadata correctness, transcription quality, visual-description fidelity, timestamp alignment, scene-candidate quality, artifact integrity, cache reuse and interrupted batch recovery. Separate deterministic measurements from model interpretations and human-reviewed findings. Use representative media inputs with documented expected outputs and limitations. Compare compute backends under controlled workloads.

## 15. Orchestration Evaluation
Evaluate task completion, evidence quality, repeated-action detection, failed-approach repetition, stopping conditions, planning overhead, delegation overhead and resource efficiency. Compare single-session execution against optional collaborative workflows on equivalent objectives. Verify capability inheritance and task isolation. Do not reward greater tool-call volume or more delegated workers without improved outcomes.

## 16. Performance and Resource Benchmarks
Measure request-validation latency, database transaction latency, scheduler throughput, event delivery latency, retrieval latency, context construction time, artifact transfer throughput, peak memory, CPU utilization, GPU memory and storage growth. Report median and tail latency with workload details. Establish workload-specific budgets on representative local hardware before setting fixed performance thresholds. Include constrained-resource and concurrent-session scenarios.

## 17. Provisional Release Gates
Require zero observed unauthorized cross-session disclosures and successful unauthorized executions in the defined acceptance suite. Require zero incorrect destinations across an initial 10000 simulated delivery scenarios. Require no duplicate authoritative commits in supported idempotency tests and no silent loss of durably accepted work in defined crash tests. Require all supported regression tests to pass. Target at least 95 percent critical-fact retrieval recall and below 1 percent unsupported-memory assertions on a labeled representative corpus. Require matching artifact integrity digests, verified cancellation outcomes and successful isolated backup restoration. Require a representative 72-hour runtime soak test before broad production release. These targets are provisional and do not constitute guarantees beyond the evaluated workload and threat model.

## 18. Statistical Interpretation
Report evaluation corpus size, workload distribution, random seeds where relevant, test coverage and observed failure counts. Zero observed failures does not establish zero real-world risk. Use appropriate confidence intervals for sampled quality and reliability estimates. Track regressions against versioned baselines. Do not hide unsuccessful cases behind aggregate averages.

## 19. Observability Requirements
Correlate session, operation, attempt, event and delivery identities across authorized diagnostics. Track errors, queue pressure, resource reservations, process recovery, storage health and delivery uncertainty. Bound metric cardinality and diagnostic output. Make failures visible without exposing unrelated private information. Record enough evidence to reproduce important defects.

## 20. Continuous Integration
Run deterministic unit and contract tests on every relevant change. Run isolated integration, migration and security regression suites before merging affected modules. Run browser compatibility, fault-injection and longer performance workloads at appropriate release stages. Produce versioned test reports and retain required failure evidence. Flaky critical tests must be diagnosed rather than ignored or repeatedly rerun until they pass.

## 21. Release Evidence
Each release candidate must include a software version, source revision, dependency inventory, supported platform matrix, migration status, test report, known limitations, unresolved risk register, backup validation and rollback evidence. Separate experimental capabilities from generally enabled features. Security-critical failures block release. Exceptions for noncritical issues require explicit documented acceptance and a remediation plan.

## 22. Implementation Sequence
First preserve the existing regression baseline and introduce reproducible isolated fixtures. Add invariant tests alongside durable identity and authorization modules. Introduce crash recovery and execution lifecycle tests with the runtime. Add provider delivery tests before enabling concurrent automation. Extend evaluation to memory, multimodal processing and optional orchestration as those modules become available. Complete release-specific soak, recovery and migration validation before production deployment.

## 23. Open Decisions
Finalize exact test fixtures, property-based test tooling, benchmark workloads, statistical sample sizes, hardware-specific performance thresholds, compatibility environments, release automation and accepted residual risks through implementation-level evaluation. The release gates described here are proposed requirements, not achieved results.
