# AgyBridge vNext development preview

This repository contains an experimental Rust rewrite alongside the historical Node.js implementation. The Rust daemon currently supports two pure tools: system_version and synthetic_echo. It is not yet a replacement for the existing desktop bridge.

## Build from source

Install stable Rust and Cargo, a platform C compiler, Git, and Python 3 for the smoke test. SQLite is bundled with the Rust build.

    cargo build --release -p agybridge-daemon --locked
    cargo test --workspace --locked
    python3 scripts/smoke-test.py

On Windows, use python instead of python3 where appropriate. The executable is named agybridge-daemon.exe on Windows.

## Supported development modes

Without arguments, the executable accepts one JSON request through standard input and returns one JSON response.

The experimental HTTP mode uses the serve subcommand and defaults to port 3101. It requires an independently generated random 256-bit access key supplied through the AGYBRIDGE_ALPHA_KEY process environment variable. Never commit or publish that key. HTTP access is restricted to IPv4 loopback. Browser origins are currently rejected.

## Current limitations

Browser integration, persistent HTTP session routing, privileged tool execution, delivery reconciliation and comprehensive security review are unfinished. Do not expose this development server to the internet. Do not treat the historical Node.js implementation as a security-reviewed fallback.

Linux x86-64 development has been tested locally. Windows and macOS builds remain unverified until CI and real-system smoke tests pass.
