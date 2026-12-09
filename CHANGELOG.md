# Changelog

## Full-tool connector 3.1.1

- Retained the complete 52-tool Node.js runtime and Chrome/Firefox connectors.
- Unified manual and automatic request scanning.
- Removed implicit last-active-tab result routing.
- Added URL and document identity checks for conversation-bound delivery.
- Changed new-installation defaults to explicit approval and manual submission.
- Added conversation-routing regression tests.
- Background process status remains accessible through command_status; unsolicited completion delivery is disabled until ownership is established.
- The separate Rust connector remains experimental.


## Chrome connector 0.1.4 — development preview

- Added bounded Rust Native Messaging transport and persistent pure-tool execution.
- Added Linux native host registration utility.
- Added a shared registry covering eight web AI providers.
- Added manual request approval, manual JSON entry and clipboard fallback controls.
- Added experimental tab-scoped result restoration.
- Improved Gemini composer selection, nested editor handling and ambiguity diagnostics.
- Retained the legacy Node.js bridge separately.

Known limitations: only two pure demonstration tools are available; live browser integration and cross-platform installation require further validation.
