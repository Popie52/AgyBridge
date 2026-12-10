#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"

ENV_FILE=".agybridge.env"
DEFAULT_WS="$HOME/agybridge-workspace"

if [ "${1:-}" = "--reconfigure" ] || [ ! -f "$ENV_FILE" ]; then
  echo "=== AgyBridge MCP Setup ==="
  read -r -p "Project workspace folder path [$DEFAULT_WS]: " WS_PATH
  WS_PATH="${WS_PATH:-$DEFAULT_WS}"
  WS_PATH="${WS_PATH/#\~/$HOME}"
  mkdir -p "$WS_PATH"
  echo "Open AgyBridge > Daemon Connection Settings and copy the exact extension origin."
  echo "Chrome uses chrome-extension://; Firefox uses moz-extension://."
  while true; do
    read -r -p "Allowed extension origin(s), comma-separated: " EXT_ORIGIN
    if node -e 'const origins=process.argv[1].split(",").map(s=>s.trim()); const valid=origins.length>0&&origins.every(s=>/^(chrome-extension:\/\/[a-p]{32}|moz-extension:\/\/[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})$/i.test(s)); if(!valid)process.exit(1)' "$EXT_ORIGIN"; then
      break
    fi
    echo "Invalid origin. Paste the exact browser extension origin, without a trailing slash."
  done
  cat > "$ENV_FILE" <<EOF
MCP_WORKSPACE="$WS_PATH"
MCP_ALLOWED_ORIGIN="$EXT_ORIGIN"
MCP_PORT="3100"
EOF
  chmod 600 "$ENV_FILE"
  echo "Saved config to $ENV_FILE (re-run with --reconfigure anytime)."
fi

exec node agybridge-mcp-daemon.mjs
