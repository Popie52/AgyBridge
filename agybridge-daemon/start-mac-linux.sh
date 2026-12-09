#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"

ENV_FILE=".agybridge.env"
DEFAULT_WS="$HOME/agybridge-workspace"
DEFAULT_ORIGIN="chrome-extension://bgdepldclbcpphjbdibnbpkmkompchja"

if [ "${1:-}" = "--reconfigure" ] || [ ! -f "$ENV_FILE" ]; then
  echo "=== AgyBridge MCP Setup ==="
  read -r -p "Project workspace folder path [$DEFAULT_WS]: " WS_PATH
  WS_PATH="${WS_PATH:-$DEFAULT_WS}"
  WS_PATH="${WS_PATH/#\~/$HOME}"
  mkdir -p "$WS_PATH"
  read -r -p "Allowed Extension Origin(s) comma-separated [$DEFAULT_ORIGIN]: " EXT_ORIGIN
  EXT_ORIGIN="${EXT_ORIGIN:-$DEFAULT_ORIGIN}"
  cat > "$ENV_FILE" <<EOF
MCP_WORKSPACE="$WS_PATH"
MCP_ALLOWED_ORIGIN="$EXT_ORIGIN"
MCP_PORT="3100"
EOF
  chmod 600 "$ENV_FILE"
  echo "Saved config to $ENV_FILE (re-run with --reconfigure anytime)."
fi

exec node agybridge-mcp-daemon.mjs
