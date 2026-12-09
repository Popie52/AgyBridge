# ADR-001: Rust-based vNext Core

Date: 2026-12-09
Status: Proposed for adoption

## Decision
Implement the new AgyBridge daemon and authoritative runtime in Rust. Retain browser extensions in JavaScript with incremental TypeScript migration. Retain Python and native executables for specialized AI and multimedia workloads.

## Rationale
AgyBridge requires persistent independent sessions, concurrent execution, process supervision, bounded-memory streaming, resource scheduling, durable storage and long-running reliability. Rust provides explicit ownership, native concurrency and fine-grained resource management suitable for these requirements.

## Implementation approach
Start with a Cargo workspace containing core and daemon crates. Use internal modules for identity, protocol, storage, authorization, execution, events and memory. Extract additional crates only where architectural boundaries justify them. Candidate dependencies include Tokio, Axum, Serde, rusqlite, tracing, uuid, sha2 and thiserror. Verify compatibility and pin resolved dependency versions before relying on them.

## Migration
Preserve the existing Node.js daemon and browser extensions as functional reference and rollback option. Implement the new protocol, identity, storage and execution foundations before incrementally migrating existing tools. Legacy compatibility must not bypass authorization or session ownership.

## Validation
Benchmark equivalent Node.js and Rust workloads. Measure idle RSS, startup, request latency, concurrent sessions, artifact streaming memory, process supervision, database durability and long-running stability. Repeat persistence and crash tests against the Rust storage implementation. Existing synthetic Node.js results do not establish Rust performance.

## Constraints
The local Rust toolchain is available at version 1.100.0. Cargo, Clippy, Rustfmt, GCC, Clang and pkg-config are installed. Persistent storage has approximately 26 GB free. Limit compilation parallelism and avoid unnecessary build artifacts while historical integrity verification remains active.

## Outstanding requirements
Complete the data model and security threat model. Preserve existing security restrictions. Historical recovery remains partial. No production cutover until compatibility, security, recovery and regression gates pass.

## Consequences
Higher initial migration effort and compilation costs. Potentially lower runtime memory and improved resource control, subject to measurement. Existing architecture contracts remain applicable except where runtime-specific implementation details require revision.
