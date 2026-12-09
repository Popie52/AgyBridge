$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot
$envFile = ".agybridge.env"
if (-not (Test-Path $envFile)) {
  Write-Host "=== AgyBridge MCP First-Time Setup ==="
  $ws = Read-Host "Project workspace folder path (e.g. C:\Users\you\projects\my-app)"
  New-Item -ItemType Directory -Force -Path $ws | Out-Null
  $origin = Read-Host "Browser Extension Origin from popup (moz-extension://... or chrome-extension://...)"
  @"
MCP_WORKSPACE="$ws"
MCP_ALLOWED_ORIGIN="$origin"
MCP_PORT="3100"
"@ | Set-Content -Path $envFile -Encoding UTF8
}
node agybridge-mcp-daemon.mjs
