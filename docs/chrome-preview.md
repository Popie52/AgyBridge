# Chrome connector — development preview v0.1.4

## Linux installation

1. Build the Rust executable from the repository root: `cargo build --release -p agybridge-daemon --locked`.
2. Open `chrome://extensions`, enable Developer mode, choose Load unpacked and select `extensions/chrome`.
3. Copy the extension ID displayed by Chrome. Register the native host using `scripts/register-native-host.py` and the options documented below.
4. Reload the extension and refresh the AI website.
5. Open the popup, initialize the conversation or copy the initialization prompt, and send it manually.
6. Capture a tool request or enter its JSON manually. Review and approve it before execution. Insert or copy the result back into the originating chat.

### Registration utility usage

```text
usage: register-native-host.py [-h] --extension-id EXTENSION_ID [--install]

Register the experimental AgyBridge native host for Chrome on Linux.

options:
  -h, --help            show this help message and exit
  --extension-id EXTENSION_ID
  --install             Apply registration; otherwise preview only
```

Chrome launches the registered Rust host automatically. No separate HTTP server is needed for this connector. Do not stop the legacy daemon if the legacy extension is still in use.

## Provider coverage

| Provider | Configured host | Live compatibility |
|---|---|---|
| ChatGPT | chatgpt.com, chat.openai.com | Pending verification |
| Claude | claude.ai | Pending verification |
| Gemini | gemini.google.com | Pending verification |
| Google AI Studio | aistudio.google.com | Pending verification |
| DeepSeek | chat.deepseek.com | Pending verification |
| Grok | grok.com | Pending verification |
| Perplexity | www.perplexity.ai | Pending verification |
| Qwen | chat.qwen.ai | Pending verification |

Configured selectors are experimental. Website changes can break capture and insertion. Manual JSON entry and clipboard controls provide fallback paths.

## First connection test

Paste the following into the manual request input, review it, and approve execution:

```json
{"version":1,"message_type":"tool_request","request_id":"agy-browser-test-001","tool":"system_version","schema_version":1,"arguments":{}}
```

The expected successful response contains status `completed` and the runtime version. Only `system_version` and `synthetic_echo` are currently available. Use a fresh request ID for a different request.

## Troubleshooting

- Composer unavailable: click inside the intended empty chat editor, reopen the popup and retry. Use the clipboard fallback if detection fails.
- Native host unavailable: check the registration utility, executable permissions and the exact extension ID. Inspect the extension service worker errors in Chrome.
- After changing the extension files, reload the unpacked extension and refresh the website.
- When testing the new connector, avoid having both connectors manipulate the same conversation.

## Current limitations

The native launcher has been tested directly on Linux with a framed request and a successful Rust response. A complete live Chrome-to-host round trip and all provider adapters still need verification. The registration utility is Linux-specific. Windows and macOS installation are not verified. Result recovery is experimental and scoped to a tab and URL, not a durable browser conversation identity. External command execution, filesystem access, unattended automation, and secure workspace authorization are not implemented in the new connector. Do not treat this preview as production-ready.
