<p align="center">
  <img src="assets/brand/banner.svg" alt="AgyBridge — Your AI. Your machine." width="100%">
</p>
<p align="center">
  <a href="https://github.com/Popie52/AgyBridge/actions/workflows/rust-ci.yml"><img alt="Rust CI" src="https://github.com/Popie52/AgyBridge/actions/workflows/rust-ci.yml/badge.svg"></a>
  <img alt="Status: development preview" src="https://img.shields.io/badge/status-development_preview-818cf8">
  <img alt="Architecture: local first" src="https://img.shields.io/badge/architecture-local--first-0891b2">
</p>
<p align="center"><a href="#quick-start">Quick start</a> · <a href="#architecture">Architecture</a> · <a href="#development-status">Roadmap</a> · <a href="DEVELOPING.md">Development</a></p>

## What is AgyBridge?

AgyBridge is a local-first infrastructure project designed to connect browser-based AI assistants with developer environments, local tools and persistent execution sessions.

The project is evolving from a JavaScript desktop bridge into a Rust-based runtime focused on reliable execution, explicit authorization, session isolation and durable results.

> **Development preview:** The Rust runtime now includes a Chrome Native Messaging connector (v0.1.4), durable pure-tool execution and authenticated loopback HTTP. The legacy 52-tool Node.js bridge remains available. The Rust connector is an experimental preview, not yet a replacement for the legacy bridge.

## Architecture

```mermaid
flowchart LR
    A[AI assistant] --> B[Browser extension]
    B -->|Native Messaging| C[Rust daemon]
    C --> D[Strict protocol and validation]
    D --> E[Persistent operation ledger]
    E --> F[SQLite result outbox]
    D --> G[Pure tool registry]
    G -. Future secure runtime .-> H[Local developer tools]
```

The Rust library includes persistent sessions, versioned workspace associations, request fingerprints, binding-scoped event replay and atomic pure-tool result publication. Native Messaging supports SQLite-backed pure-tool execution. The separate HTTP service exposes pure tools without persistent session routing. Chrome launches the registered native host automatically; the new connector does not require an HTTP server.

## Quick start

Clone the repository using your authorized GitHub account. Install stable Rust, Cargo, a platform C compiler and Python 3.

```bash
cargo build --release -p agybridge-daemon --locked
cargo test --workspace --locked
python scripts/smoke-test.py
```

On systems where Python 3 is named `python3`, use that command instead. Bundled SQLite removes the need for a separately installed SQLite development library.

See [DEVELOPING.md](DEVELOPING.md) for HTTP mode and platform requirements.

## Browser connector preview

See [Chrome connector installation and troubleshooting](docs/chrome-preview.md) and [CHANGELOG.md](CHANGELOG.md).

## Development status

| Capability | Status |
|---|---|
| Rust core and strict protocol | Implemented |
| Persistent session and operation storage | Implemented |
| Atomic pure-tool results and delivery records | Implemented |
| Authenticated loopback HTTP | Implemented; pure tools only |
| Linux, Windows and macOS CI | Configured; cross-platform results pending verification |
| Persistent HTTP session routing | In development |
| Chrome Native Messaging transport | Implemented; launcher smoke-tested on Linux |
| Eight AI provider configurations | Implemented; live compatibility unverified |
| Manual approval and clipboard fallbacks | Implemented; browser testing pending |
| Native host registration | Linux development utility |
| Secure external tool execution | Planned |
| Context and memory engine | Planned |
| Multimodal and agent orchestration | Planned |

## Repository layout

| Path | Purpose |
|---|---|
| `crates/agybridge-core` | Rust protocol, identity, lifecycle and persistent storage |
| `crates/agybridge-daemon` | Rust executable and loopback HTTP service |
| `agybridge-daemon` | Historical Node.js desktop bridge |
| `extensions/chrome` | New Rust-backed Chrome connector |
| `scripts/register-native-host.py` | Linux native host registration utility |
| `agybridge-extension` | Legacy Chrome connector |
| `agybridge-extension-firefox` | Historical Firefox connector |
| `docs/architecture` | Design drafts and implementation contracts |
| `assets/brand` | Product identity and reusable graphics |

## Security and limitations

Keep the experimental server restricted to localhost. The legacy runtime is not a security-reviewed fallback. Do not expose either runtime to untrusted networks. Privileged execution, browser enrollment, delivery reconciliation and comprehensive security review remain unfinished.

## Documentation

- [Development guide](DEVELOPING.md)
- [Architecture documents](docs/architecture)
- [Historical setup documentation](docs/legacy/README.md)
- [Brand guidelines](assets/brand/BRAND.md)

## License

A distribution license has not yet been selected.

---
<p align="center"><strong>Your AI. Your machine.</strong></p>
