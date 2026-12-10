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

AgyBridge connects browser-based AI assistants to local developer tools. Its complete Node.js runtime exposes 52 tools covering filesystem operations, terminal execution, project inspection, code editing, Git, databases, browser operations, workspace management and artifact delivery.

## Full AgyBridge installation

Use the complete desktop runtime in `agybridge-daemon` with `agybridge-extension` for Chrome or `agybridge-extension-firefox` for Firefox.

### Quick installation

1. Install Node.js 22 or newer.
2. Start the desktop runtime using the platform startup script in `agybridge-daemon`.
3. In Chrome, open `chrome://extensions`, enable Developer mode and load the unpacked `agybridge-extension` directory. Firefox users should load `agybridge-extension-firefox`.
4. Configure the local connection in the extension popup and select your intended workspace.
5. Initialize the AI conversation and review tool requests.

See [Chrome and Firefox connection setup](docs/connection-setup.md) for origin registration and troubleshooting.

See the [full installation guide](docs/legacy/README.md) for additional dependencies and configuration.

New installations default to explicit approval. Existing installations may retain their settings.

The experimental Rust connector in `extensions/chrome` is not a replacement for the complete extension and currently exposes only two demonstration tools.

## Rust backend development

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

## Build the Rust backend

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
| `agybridge-daemon` | Complete 52-tool desktop runtime |
| `extensions/chrome` | New Rust-backed Chrome connector |
| `scripts/register-native-host.py` | Linux native host registration utility |
| `agybridge-extension` | Complete Chrome connector |
| `agybridge-extension-firefox` | Complete Firefox connector |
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
