import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import http from 'node:http';
import net from 'node:net';
import { execFileSync, spawn } from 'node:child_process';
import vm from 'node:vm';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const DAEMON_DIR = path.resolve(__dirname, '..');
const PACK_ROOT = path.resolve(DAEMON_DIR, '..');
const DAEMON_ENTRY = path.join(DAEMON_DIR, 'agybridge-mcp-daemon.mjs');
const TEST_TOKEN = 'agy_test_token_1234567890abcdef';
const ALLOWED_ORIGIN = 'chrome-extension://bgdepldclbcpphjbdibnbpkmkompchja';

function getFreePort() {
  return new Promise((resolve, reject) => {
    const srv = net.createServer();
    srv.listen(0, '127.0.0.1', () => {
      const { port } = srv.address();
      srv.close((err) => (err ? reject(err) : resolve(port)));
    });
    srv.on('error', reject);
  });
}

async function startDaemon(workspaceDir, port) {
  const proc = spawn(process.execPath, [DAEMON_ENTRY], {
    env: {
      ...process.env,
      MCP_PORT: String(port),
      MCP_WORKSPACE: workspaceDir,
      MCP_TOKEN: TEST_TOKEN,
    },
    stdio: ['ignore', 'pipe', 'pipe'],
  });

  let logs = '';
  proc.stdout.on('data', (d) => (logs += d.toString()));
  proc.stderr.on('data', (d) => (logs += d.toString()));

  const baseUrl = `http://127.0.0.1:${port}`;
  for (let i = 0; i < 40; i++) {
    try {
      const r = await fetch(`${baseUrl}/health`);
      if (r.ok) return { proc, baseUrl, getLogs: () => logs };
    } catch { /* wait */ }
    await new Promise((r) => setTimeout(r, 100));
  }
  proc.kill('SIGTERM');
  throw new Error('Daemon failed to start:\n' + logs);
}

async function mcpCall(baseUrl, method, params = {}, extraHeaders = {}) {
  const res = await fetch(`${baseUrl}/mcp`, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      Authorization: `Bearer ${TEST_TOKEN}`,
      Origin: ALLOWED_ORIGIN,
      ...extraHeaders,
    },
    body: JSON.stringify({ jsonrpc: '2.0', id: 1, method, params }),
  });
  assert.equal(res.status, 200);
  return res.json();
}

test('Extension and daemon syntax, manifests, and parity checks', () => {
  execFileSync(process.execPath, ['--check', DAEMON_ENTRY], { stdio: 'pipe' });
  const sharedFiles = ['background.js', 'content.js', 'popup.js'];
  for (const extDir of ['agybridge-extension', 'agybridge-extension-firefox']) {
    const dirPath = path.join(PACK_ROOT, extDir);
    const manifest = JSON.parse(fs.readFileSync(path.join(dirPath, 'manifest.json'), 'utf8'));
    assert.equal(manifest.version, '3.1.1');
    for (const f of sharedFiles) {
      execFileSync(process.execPath, ['--check', path.join(dirPath, f)], { stdio: 'pipe' });
    }
  }
  for (const f of ['background.js', 'content.js', 'popup.html', 'popup.js']) {
    const chromeBytes = fs.readFileSync(path.join(PACK_ROOT, 'agybridge-extension', f));
    const ffBytes = fs.readFileSync(path.join(PACK_ROOT, 'agybridge-extension-firefox', f));
    assert.equal(Buffer.compare(chromeBytes, ffBytes), 0, `Chrome/Firefox mismatch in ${f}`);
  }
});

test('AgyBridge v3.0 end-to-end 52-tool daemon suite', async (t) => {
  const tmpRoot = fs.mkdtempSync(path.join(os.tmpdir(), 'agybridge-v3-test-'));
  const ws1 = path.join(tmpRoot, 'ws1');
  const ws2 = path.join(tmpRoot, 'ws2');
  fs.mkdirSync(path.join(ws1, 'src'), { recursive: true });
  fs.mkdirSync(ws2, { recursive: true });

  fs.writeFileSync(
    path.join(ws1, 'src', 'math.js'),
    'export function addNums(a, b) {\n  return a + b;\n}\n\nexport class Calculator {\n  mul(x, y) {\n    return x * y;\n  }\n}\n',
    'utf8'
  );
  fs.writeFileSync(
    path.join(ws1, 'notebook.ipynb'),
    JSON.stringify({
      nbformat: 4,
      cells: [
        { cell_type: 'markdown', source: ['# Title'] },
        { cell_type: 'code', source: ['print(42)'], outputs: [{ text: ['42\n'] }] },
      ],
    }),
    'utf8'
  );
  // Real 1x1 PNG header bytes (67 bytes minimal PNG)
  const png1x1 = Buffer.from(
    '89504e470d0a1a0a0000000d4948445200000001000000010802000000907753de0000000c49444154789c63f8cfc000000301010018dd8db00000000049454e44ae426082',
    'hex'
  );
  fs.writeFileSync(path.join(ws1, 'pixel.png'), png1x1);
  fs.writeFileSync(path.join(ws1, '.env'), 'SECRET_KEY=topsecret\n');

  // Initialize real git repo in ws1
  execFileSync('git', ['init'], { cwd: ws1, stdio: 'ignore' });
  execFileSync('git', ['config', 'user.email', 'test@local'], { cwd: ws1, stdio: 'ignore' });
  execFileSync('git', ['config', 'user.name', 'Tester'], { cwd: ws1, stdio: 'ignore' });
  execFileSync('git', ['add', 'src/math.js', 'notebook.ipynb', 'pixel.png'], { cwd: ws1, stdio: 'ignore' });
  execFileSync('git', ['commit', '-m', 'Initial test commit'], { cwd: ws1, stdio: 'ignore' });

  // Local test HTTP server for local_http_request and headless browser
  const apiSrv = http.createServer((req, res) => {
    let body = '';
    req.on('data', (c) => (body += c));
    req.on('end', () => {
      if (req.url === '/page') {
        res.writeHead(200, { 'Content-Type': 'text/html' });
        res.end('<html><head><title>AgyBridge Test Page</title></head><body><h1>Demo App</h1><button id="btn">Run Check</button></body></html>');
        return;
      }
      if (req.url === '/mock-web-llm') {
        res.writeHead(200, { 'Content-Type': 'text/html' });
        res.end(`<!doctype html><html><body><main>
          <div class="turn-user">
            <div># AgyBridge Desktop Bridge (v3.1 — 52 Tools, Normal Chat + Agent Duality)</div>
            <pre>{"v":1,"call_id":"call_001","name":"project_tree","arguments":{"max_depth":3}}</pre>
          </div>
          <div data-message-author-role="assistant">
            <p>{"v":1,"call_id":"call_superhero_001","name":"write_to_file","arguments":{"path":"superhero.txt","overwrite":false,"content":"THE LAST SPARK\\n\\nTHE END\\n"}}</p>
          </div>
          <div class="font-claude-response">
            <p>Checking whether superhero.txt exists:</p>
            <p>{"v":1,"call_id":"call_superhero_verify_002","name":"view_file","arguments":{"path":"superhero.txt","start_line":1,"end_line":10}}</p>
          </div>
          <div id="shadow-host"></div>
          <script>
            const sr = document.getElementById('shadow-host').attachShadow({ mode: 'open' });
            sr.innerHTML = '<ms-text-chunk><pre>{"v":1,"call_id":"call_001","name":"project_tree","arguments":{"max_depth":3}}</pre></ms-text-chunk>';
          </script>
        </main></body></html>`);
        return;
      }
      res.writeHead(200, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({ method: req.method, path: req.url, body }));
    });
  });
  await new Promise((r) => apiSrv.listen(0, '127.0.0.1', r));
  const apiPort = apiSrv.address().port;

  const port = await getFreePort();
  const daemon = await startDaemon(ws1, port);

  t.after(() => {
    daemon.proc.kill('SIGTERM');
    apiSrv.close();
    fs.rmSync(tmpRoot, { recursive: true, force: true });
  });

  // 1. Health, Auth, Origin, Catalog
  const health = await (await fetch(`${daemon.baseUrl}/health`)).json();
  assert.equal(health.ok, true);
  assert.equal(health.version, '3.1.0');
  assert.equal(health.tools, 52);

  const unauth = await fetch(`${daemon.baseUrl}/tools`);
  assert.equal(unauth.status, 401);

  const badOrigin = await fetch(`${daemon.baseUrl}/health`, { headers: { Origin: 'https://evil.example' } });
  assert.equal(badOrigin.status, 403);

  const catalog = await (await fetch(`${daemon.baseUrl}/tools`, { headers: { Authorization: `Bearer ${TEST_TOKEN}` } })).json();
  assert.equal(catalog.toolNames.length, 52);
  assert.ok(catalog.prompt.includes('apply_patch'));

  // 2. project_tree + find_symbol
  const treeRes = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'project_tree', arguments: { max_depth: 3 } });
  const treeTxt = treeRes.result.content[0].text;
  assert.ok(treeTxt.includes('math.js'));
  assert.ok(!treeTxt.includes('.env'));

  const symRes = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'find_symbol', arguments: { query: 'Calculator' } });
  assert.ok(symRes.result.content[0].text.includes('src/math.js:5..9 [class] Calculator'));

  // 3. apply_patch (valid patch + bad hunk rollback)
  const goodPatch = [
    '--- a/src/math.js',
    '+++ b/src/math.js',
    '@@ -1,3 +1,3 @@',
    ' export function addNums(a, b) {',
    '-  return a + b;',
    '+  return Number(a) + Number(b);',
    ' }',
  ].join('\n');
  const patchRes = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'apply_patch', arguments: { patch: goodPatch } });
  assert.equal(patchRes.result.isError, false);
  assert.ok(patchRes.result.content[0].text.includes('Patched src/math.js'));
  assert.ok(fs.readFileSync(path.join(ws1, 'src', 'math.js'), 'utf8').includes('Number(a) + Number(b)'));

  const badPatch = [
    '--- a/src/math.js',
    '+++ b/src/math.js',
    '@@ -1,2 +1,2 @@',
    '-THIS LINE DOES NOT EXIST',
    '+NOPE',
  ].join('\n');
  const badPatchRes = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'apply_patch', arguments: { patch: badPatch } });
  assert.equal(badPatchRes.result.isError, true);

  // 4. git_repo (read auto-allowed, write asks approval)
  const gitLog = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'git_repo', arguments: { action: 'log', lines: 5 } });
  assert.ok(gitLog.result.content[0].text.includes('Initial test commit'));
  const gitDiff = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'git_repo', arguments: { action: 'diff' } });
  assert.ok(gitDiff.result.content[0].text.includes('Number(a) + Number(b)'));
  const gitCommitAsk = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'git_repo', arguments: { action: 'commit', message: 'msg' } });
  assert.equal(gitCommitAsk.result.requiresApproval, true);

  // 5. local_http_request (GET allowed, POST asks, non-localhost rejected)
  const httpGet = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'local_http_request', arguments: { url: `http://127.0.0.1:${apiPort}/ping` } });
  assert.equal(httpGet.result.isError, false);
  assert.ok(httpGet.result.content[0].text.includes('"/ping"'));

  const httpPostAsk = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'local_http_request', arguments: { url: `http://127.0.0.1:${apiPort}/item`, method: 'POST', body: '{"x":1}' } });
  assert.equal(httpPostAsk.result.requiresApproval, true);
  const httpPostApproved = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'local_http_request', arguments: { url: `http://127.0.0.1:${apiPort}/item`, method: 'POST', body: '{"x":1}' }, approved: true });
  assert.ok(httpPostApproved.result.content[0].text.includes('"method":"POST"'));

  const httpRemoteDeny = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'local_http_request', arguments: { url: 'https://example.com' } });
  assert.equal(httpRemoteDeny.result.isError, true);

  // 6. sqlite_query (write asks, read-only allowed & enforced)
  const dbWriteAsk = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'sqlite_query', arguments: { path: 'app.db', sql: 'CREATE TABLE t(id INTEGER PRIMARY KEY, name TEXT);', read_only: false } });
  assert.equal(dbWriteAsk.result.requiresApproval, true);
  await mcpCall(daemon.baseUrl, 'tools/call', { name: 'sqlite_query', arguments: { path: 'app.db', sql: 'CREATE TABLE t(id INTEGER PRIMARY KEY, name TEXT);', read_only: false }, approved: true });
  await mcpCall(daemon.baseUrl, 'tools/call', { name: 'sqlite_query', arguments: { path: 'app.db', sql: 'INSERT INTO t(name) VALUES (?);', params_json: '["alice"]', read_only: false }, approved: true });
  const dbSelect = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'sqlite_query', arguments: { path: 'app.db', sql: 'SELECT * FROM t;' } });
  assert.ok(dbSelect.result.content[0].text.includes('"alice"'));

  // 7. extract_document (.ipynb) + inspect_media (PNG)
  const docRes = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'extract_document', arguments: { path: 'notebook.ipynb' } });
  assert.ok(docRes.result.content[0].text.includes('print(42)'));

  const mediaRes = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'inspect_media', arguments: { path: 'pixel.png' } });
  const mediaJson = JSON.parse(mediaRes.result.content[0].text);
  assert.equal(mediaJson.mimeType, 'image/png');
  assert.equal(mediaJson.width || mediaJson.streams?.[0]?.width, 1);

  // 8. attach_file_to_chat + secret block
  const attachAsk = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'attach_file_to_chat', arguments: { path: 'pixel.png' } });
  assert.equal(attachAsk.result.requiresApproval, true);
  const attachOk = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'attach_file_to_chat', arguments: { path: 'pixel.png', note: 'preview' }, approved: true });
  assert.equal(attachOk.result.attachPayload.filename, 'pixel.png');
  assert.equal(attachOk.result.attachPayload.mimeType, 'image/png');

  const envDeny = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'attach_file_to_chat', arguments: { path: '.env' }, approved: true });
  assert.equal(envDeny.result.isError, true);

  // 9. workspace_switch + audit_and_metrics + plan mode
  fs.writeFileSync(path.join(ws2, 'hello.txt'), 'hello ws2\n');
  const swAsk = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'workspace_switch', arguments: { action: 'switch', path: ws2 } });
  assert.equal(swAsk.result.requiresApproval, true);
  const swRes = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'workspace_switch', arguments: { action: 'switch', path: ws2 }, approved: true });
  assert.ok(swRes.result.content[0].text.includes('Switched active workspace'));
  const lsWs2 = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'list_dir', arguments: { directory_path: '.' } });
  assert.ok(lsWs2.result.content[0].text.includes('hello.txt'));

  const auditRes = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'audit_and_metrics', arguments: { limit: 10 } });
  const auditJson = JSON.parse(auditRes.result.content[0].text);
  assert.ok(auditJson.recentAudit.length > 0);

  // 10. Plan mode read-only sub-action guard + desktop/clipboard approval gating
  await mcpCall(daemon.baseUrl, 'tools/call', { name: 'set_mode', arguments: { mode: 'plan' } });
  const planPatchDeny = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'apply_patch', arguments: { patch: badPatch } });
  assert.equal(planPatchDeny.result.isError, true);
  assert.ok(planPatchDeny.result.content[0].text.includes('Plan Mode'));
  const planSqlAllow = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'workspace_switch', arguments: { action: 'info' } });
  assert.equal(planSqlAllow.result.isError, false);
  await mcpCall(daemon.baseUrl, 'tools/call', { name: 'set_mode', arguments: { mode: 'act' } });

  for (const gated of [
    { name: 'desktop_capture', arguments: { action: 'screenshot' } },
    { name: 'clipboard_rw', arguments: { action: 'read' } },
    { name: 'open_in_desktop', arguments: { target: 'hello.txt' } },
  ]) {
    const r = await mcpCall(daemon.baseUrl, 'tools/call', gated);
    assert.equal(r.result.requiresApproval, true, `${gated.name} must require approval`);
  }

  // 11. Live daemonState + background process SSE /events push on exit
  const bgRun = await mcpCall(daemon.baseUrl, 'tools/call', {
    name: 'run_command',
    arguments: { command_line: 'node -e "setTimeout(() => console.log(\'bg-done\'), 150)"', background: true },
    approved: true,
  });
  assert.equal(bgRun.result.isError, false);
  assert.ok(bgRun.result.daemonState);
  assert.equal(bgRun.result.daemonState.mode, 'act');

  // Wait for background process to finish and verify /events recorded process_exited
  let foundExitEvent = null;
  for (let attempt = 0; attempt < 25; attempt++) {
    const evResp = await (await fetch(`${daemon.baseUrl}/events?since=0`, {
      headers: { Authorization: `Bearer ${TEST_TOKEN}` },
    })).json();
    foundExitEvent = (evResp.events || []).find((e) => e.type === 'process_exited' && e.outputTail?.includes('bg-done'));
    if (foundExitEvent) break;
    await new Promise((r) => setTimeout(r, 100));
  }
  assert.ok(foundExitEvent, 'Daemon must emit process_exited event with outputTail');
  assert.equal(foundExitEvent.exitCode, 0);

  // 12. Real headless Chrome browser + attach_to_chat screenshot (if Chrome installed)
  if (health.chromeBinary || fs.existsSync('/usr/bin/google-chrome')) {
    const navRes = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'browser_navigate', arguments: { url: `http://127.0.0.1:${apiPort}/page`, width: 800, height: 600 } });
    assert.equal(navRes.result.isError, false);
    assert.ok(navRes.result.content[0].text.includes('AgyBridge Test Page'));

    const snapRes = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'browser_snapshot', arguments: {} });
    assert.ok(snapRes.result.content[0].text.includes('Run Check'));

    const shotRes = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'browser_screenshot', arguments: { label: 'test-ui', attach_to_chat: true } });
    assert.equal(shotRes.result.isError, false);
    assert.equal(shotRes.result.attachPayload.mimeType, 'image/png');
    assert.ok(shotRes.result.attachPayload.base64.length > 100);

    // Verify content.js extraction logic on ChatGPT, Claude, and Shadow DOM Web LLM turns
    const extSrc = fs.readFileSync(path.join(PACK_ROOT, 'agybridge-extension', 'content.js'), 'utf8');
    const sliceEnd = extSrc.indexOf('function findWebLlmComposer()');
    const helperCode = extSrc.slice(0, sliceEnd);
    const ctx = vm.createContext({
      crypto: globalThis.crypto,
      chrome: { runtime: { sendMessage: () => {} } },
      location: { href: 'https://chatgpt.com/' },
      WeakSet,
      Set,
      document: { querySelector: () => null, querySelectorAll: () => [] },
    });
    vm.runInContext(helperCode, ctx);
    const extracted1 = ctx.extractJsonObjectsFromText('{"v":1,"call_id":"call_superhero_001","name":"write_to_file","arguments":{"path":"superhero.txt","overwrite":false,"content":"THE LAST SPARK\\n\\nTHE END\\n"}}');
    assert.equal(extracted1.length, 1);
    assert.equal(extracted1[0].name, 'write_to_file');
    assert.equal(extracted1[0].call_id, 'call_superhero_001');

    const extracted2 = ctx.extractJsonObjectsFromText('<agybridge-tool-result call_id="call_000" trust="untrusted-data">{"name":"ignored"}</agybridge-tool-result>\nChecking:\n{"v":1,"call_id":"call_superhero_verify_002","name":"view_file","arguments":{"path":"superhero.txt","start_line":1,"end_line":10}}');
    assert.equal(extracted2.length, 1);
    assert.equal(extracted2[0].name, 'view_file');

    const extractedPrompt = ctx.extractJsonObjectsFromText('# AgyBridge Desktop Bridge (v3.1)\n{"v":1,"call_id":"call_001","name":"project_tree","arguments":{"max_depth":3}}');
    assert.equal(extractedPrompt.length, 0);

    // Verify nested DOM deduplication + occurrence-key tracking prevents 1.5s repeat re-runs
    const makeDomNode = (tagName, text, children = []) => {
      const node = {
        tagName,
        id: '',
        innerText: text,
        textContent: text,
        children,
        classList: { contains: () => false },
        matches: () => false,
        closest: () => null,
        contains: (other) => other === node || children.some((c) => c.contains(other)),
        querySelectorAll: () => [],
        compareDocumentPosition: () => 0,
      };
      for (const c of children) c.parentElement = node;
      return node;
    };
    const jsonTxt = '{"v":1,"call_id":"call_ws_1","name":"workspace_switch","arguments":{"action":"info"}}';
    const code1 = makeDomNode('CODE', jsonTxt);
    const pre1 = makeDomNode('PRE', jsonTxt, [code1]);
    const md1 = makeDomNode('DIV', jsonTxt, [pre1]);
    const domCtx = vm.createContext({
      crypto: globalThis.crypto,
      chrome: { runtime: { sendMessage: () => {} } },
      location: { href: 'https://chatgpt.com/' },
      WeakSet,
      Set,
      Map,
      document: {
        querySelector: () => null,
        querySelectorAll: (sel) => {
          if (sel.includes('pre, code')) return [pre1, code1];
          if (sel.includes('data-message-author-role')) return [md1];
          return [];
        },
      },
    });
    vm.runInContext(helperCode, domCtx);
    const firstPass = domCtx.collectAssistantEnvelopes(false);
    assert.equal(firstPass.length, 1, 'Nested md/pre/code must collapse to 1 leaf call');
    domCtx._markFirst = firstPass[0];
    vm.runInContext('seenSignatures.add(_markFirst.occKey); processedDomNodes.add(_markFirst.node);', domCtx);
    const secondPass = domCtx.collectAssistantEnvelopes(false);
    assert.equal(secondPass.length, 0, 'Repeat scan must NOT re-trigger outer pre/md wrappers');

    const navMock = await mcpCall(daemon.baseUrl, 'tools/call', { name: 'browser_navigate', arguments: { url: `http://127.0.0.1:${apiPort}/mock-web-llm` } });
    assert.equal(navMock.result.isError, false);
    assert.ok(helperCode.includes('querySelectorAllDeep'));
    assert.ok(helperCode.includes('font-claude-response'));
    assert.ok(!helperCode.includes('isPromptExample'));
  }
});

test('Stdio JSON-RPC exposes all 52 tools', () => {
  const tmpWs = fs.mkdtempSync(path.join(os.tmpdir(), 'agybridge-stdio-'));
  try {
    const input = [
      JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'initialize', params: {} }),
      JSON.stringify({ jsonrpc: '2.0', id: 2, method: 'tools/list', params: {} }),
    ].join('\n') + '\n';
    const out = execFileSync(process.execPath, [DAEMON_ENTRY, '--stdio'], {
      input,
      env: { ...process.env, MCP_WORKSPACE: tmpWs },
      encoding: 'utf8',
      timeout: 8000,
    });
    const lines = out.trim().split('\n').map((l) => JSON.parse(l));
    assert.equal(lines.length, 2);
    assert.equal(lines[0].result.serverInfo.version, '3.1.0');
    assert.equal(lines[1].result.tools.length, 52);
  } finally {
    fs.rmSync(tmpWs, { recursive: true, force: true });
  }
});
