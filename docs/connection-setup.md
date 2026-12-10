# Connect AgyBridge on Chrome or Firefox

Use the complete 52-tool connector in `agybridge-extension` (Chrome) or `agybridge-extension-firefox` (Firefox). The separate Rust connector is not yet feature-complete.

## macOS and Firefox

1. Install Node.js 22 or newer.
2. Open `about:debugging#/runtime/this-firefox`, choose Load Temporary Add-on and select the Firefox connector manifest.
3. Open AgyBridge and expand Daemon Connection Settings. Copy the displayed extension origin.
4. From the repository root, run `bash agybridge-daemon/start-mac-linux.sh --reconfigure`.
5. Select the intended workspace and paste the copied origin exactly. Keep the daemon terminal running.
6. Set the daemon endpoint to `http://127.0.0.1:3100/mcp` in the extension, and ensure its authentication setting matches the local daemon configuration.
7. Refresh Claude and check that AgyBridge reports 52 tools.

Temporary Firefox add-ons may need reloading after a browser restart. If the internal origin changes, reconfigure the daemon with the new exact origin.

## Troubleshooting

Run `curl -v http://127.0.0.1:3100/health` in a local terminal. Connection refused means no daemon is listening on that endpoint. A healthy terminal response does not establish that the browser origin is authorized. For HTTP 403 or a browser network/CORS error, inspect the daemon terminal and compare the actual rejected origin with the registered origin. For HTTP 401, verify the authentication configuration locally. Do not disable origin validation or expose the daemon publicly.

Chrome follows the same origin-copy and registration workflow. Do not use a Chrome extension ID when registering Firefox.

Live macOS/Firefox verification is still required.
