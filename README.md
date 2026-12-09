> **Rust vNext development preview:** See [DEVELOPING.md](DEVELOPING.md) for portable builds and testing. The Rust daemon is experimental and is not yet a replacement for the historical desktop bridge.

# AgyBridge MCP v3.0 — Complete Production Multimodal Local Desktop Pack

Includes:
- **52-tool Production Local MCP Daemon** (`agybridge-daemon/agybridge-mcp-daemon.mjs`) with Streamable HTTP (`2026-07-28`) + `--stdio` mode, dynamic runtime catalog (`/tools`), live **Workspace Root Switcher** (`/workspace/switch` & `workspace_switch`), **Unified Diff `apply_patch`**, real `.git` **`git_repo`**, **`project_tree`**, workspace-wide **`find_symbol`**, **`local_http_request`** API tester, **`sqlite_query`**, **`extract_document`** (`.ipynb`/`.pdf`/`.docx`/`.xlsx`), **`inspect_media`** (`ffprobe`/headers), approval-gated **`desktop_capture`**, **`clipboard_rw`**, **`open_in_desktop`**, **`attach_file_to_chat`**, **`audit_and_metrics`**, enhanced Chrome CDP automation (`browser_navigate` viewports, `browser_act` `select`/`hover`/`scroll`/`wait_for`, full-page/element `browser_screenshot` with auto-attach), multi-language symbol outlines, `PostToolUse` syntax diagnostics, full `mcp-policy.json` compound-shell enforcement, real shadow-git checkpoints, background process manager, Output Budgeter + Artifact Store, and append-only SHA-256 JSONL audit log.
- **Firefox MV3 & Chrome MV3 Multimodal Autopilot Extensions** (`agybridge-extension-firefox/` & `agybridge-extension/`) with permanently pinned Chrome Extension ID (`bgdepldclbcpphjbdibnbpkmkompchja`), dynamic daemon tool-catalog sync, **ChatGPT, Claude, AI Studio, Gemini, DeepSeek, Grok, Perplexity & Qwen** support, **native file/screenshot attachment into chat composers**, bulk **Approve All**, live Workspace Switcher, Background Process monitor & Kill, Audit Log viewer, interactive `ask_user` prompts, and checkpoint rewind UI.

## Quick Start (2 Minutes)

### 1. Load the Extension
- **Firefox**: Open `about:debugging#/runtime/this-firefox` → **Load Temporary Add-on…** → select `agybridge-extension-firefox/manifest.json`.
- **Chrome**: Open `chrome://extensions` → enable **Developer mode** → **Load unpacked** → select `agybridge-extension/` (or click Reload if already loaded).
- Click the **AgyBridge** toolbar icon and copy the **Extension Origin** (`moz-extension://...` or `chrome-extension://...`).

### 2. Start the Local Daemon (One Command)
**macOS / Linux:**
```bash
cd agybridge-daemon
bash start-mac-linux.sh
```
*(Saves your project folder & Extension Origin to `.agybridge.env` with `chmod 600`, and starts the 52-tool daemon on `http://127.0.0.1:3100/mcp`.)*

**Windows (PowerShell):**
```powershell
cd agybridge-daemon
powershell -ExecutionPolicy Bypass -File .\start-windows.ps1
```

### 3. Connect Your Web LLM Tab (Multimodal Autopilot)
1. Open ChatGPT, Claude, AI Studio, Gemini, DeepSeek, Grok, Perplexity, or Qwen and click **Init Chat** on the bottom-right v3.0 AgyBridge bar (then press Enter).
2. Ask the AI to map your repo (`project_tree` / `find_symbol`), apply patches (`apply_patch`), query SQLite (`sqlite_query`), test local servers (`local_http_request`), or inspect UI renders (`browser_screenshot` with `attach_to_chat: true` to paste the PNG directly back into chat!).
3. Switch projects anytime without restarting the daemon using **Workspace Root Switcher** in the extension popup.

### Optional: Run Automated Tests
```bash
cd agybridge-daemon
node --test tests/daemon.test.mjs
```

### Optional: Direct Native Client Mode (`--stdio`)
For Claude Desktop, Claude Code, Gemini CLI, or Cursor (no browser extension needed):
```json
{
  "mcpServers": {
    "agybridge": {
      "command": "node",
      "args": ["/ABSOLUTE/PATH/TO/agybridge-daemon/agybridge-mcp-daemon.mjs", "--stdio"],
      "env": { "MCP_WORKSPACE": "/Users/dev/projects/local-desktop-service" }
    }
  }
}
```
