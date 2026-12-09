const IS_APPROVAL_POPUP = new URLSearchParams(window.location.search).get('mode') === 'approval';

let KNOWN_TOOLS = [
  'list_dir', 'view_file', 'view_file_outline', 'view_code_item', 'find_by_name', 'grep_search', 'get_diagnostics', 'git_status_diff',
  'project_tree', 'find_symbol', 'git_repo',
  'replace_file_content', 'multi_replace_file_content', 'apply_patch', 'write_to_file', 'delete_file',
  'run_command', 'command_status', 'send_command_input', 'kill_process', 'read_terminal',
  'browser_navigate', 'browser_snapshot', 'browser_act', 'browser_screenshot', 'browser_console', 'web_fetch', 'local_http_request', 'attach_file_to_chat',
  'sqlite_query', 'extract_document', 'inspect_media', 'desktop_capture', 'clipboard_rw', 'open_in_desktop',
  'checkpoint_create', 'checkpoint_list', 'checkpoint_rewind', 'set_mode', 'workspace_switch', 'audit_and_metrics',
  'todo_write', 'load_skill', 'ask_user', 'describe_tool', 'fetch_artifact',
  'system_info', 'config_get_set', 'package_manager', 'port_and_service_check', 'docker_control', 'manage_workspace_config',
];

function scanActiveTabInPage(knownList) {
  const KNOWN = new Set(knownList);
  const found = [];
  const seen = new Set();
  const userSel = '[data-message-author-role="user"], [data-testid="user-message"], .font-user-message, .chat-turn-container.user, [data-turn-role="User"], user-query, .user-query-container, [data-testid="user-turn"]';
  const assistantSel = '[data-message-author-role="assistant"], [data-testid="assistant-message"], model-response, .model-response-text, .chat-turn-container.model, .ds-markdown, .prose';

  const extractFromRaw = (raw) => {
    if (!raw.includes('{') || (!raw.includes('"name"') && !raw.includes('"tool"'))) return;
    if (raw.includes('AgyBridge Desktop Bridge') || raw.includes('DUALITY RULE: Act just like a normal chat') || raw.includes('IMPORTANT: Do NOT look for a native plugin')) return;
    const cleaned = raw.replace(/<agybridge-tool-result[\s\S]*?<\/agybridge-tool-result>/g, '');
    let i = 0;
    while (i < cleaned.length) {
      if (cleaned[i] !== '{') { i++; continue; }
      let depth = 0, inStr = false, esc = false, endIdx = -1;
      for (let j = i; j < cleaned.length; j++) {
        const ch = cleaned[j];
        if (esc) { esc = false; continue; }
        if (ch === '\\' && inStr) { esc = true; continue; }
        if (ch === '"') { inStr = !inStr; continue; }
        if (inStr) continue;
        if (ch === '{') depth++;
        else if (ch === '}') { depth--; if (depth === 0) { endIdx = j; break; } }
      }
      if (endIdx === -1) break;
      try {
        const obj = JSON.parse(cleaned.slice(i, endIdx + 1));
        const toolName = obj.name || obj.tool;
        if (toolName && KNOWN.has(toolName)) {
          const args = typeof obj.arguments === 'object' && obj.arguments !== null ? obj.arguments : {};
          const callId = String(obj.call_id || ('call_' + toolName + '_' + JSON.stringify(args).length));
          const key = callId + ':' + toolName + ':' + JSON.stringify(args);
          if (!seen.has(key)) {
            seen.add(key);
            found.push({ v: 1, call_id: callId, name: toolName, arguments: args });
          }
        }
      } catch { /* ignore */ }
      i = endIdx + 1;
    }
  };

  document.querySelectorAll('pre, .cm-content').forEach((node) => {
    if (node.closest && node.closest('form, textarea, input, [contenteditable="true"], [role="textbox"], ' + userSel)) return;
    extractFromRaw(node.innerText || node.textContent || '');
  });
  document.querySelectorAll(assistantSel).forEach((node) => {
    if (node.closest && node.closest('form, textarea, input, [contenteditable="true"], [role="textbox"], ' + userSel)) return;
    const raw = node.innerText || node.textContent || '';
    if (!raw.includes('"call_id"') && !raw.includes('"arguments"')) return;
    extractFromRaw(raw);
  });
  return found;
}

function injectResultIntoActivePage(text) {
  const selectors = [
    '#prompt-textarea',
    'div.ProseMirror[contenteditable="true"]',
    '.ql-editor[contenteditable="true"]',
    'rich-textarea [contenteditable="true"]',
    '[contenteditable="true"][role="textbox"]',
    'ms-autosize-textarea textarea',
    'textarea#chat-input',
    'textarea[placeholder]',
    'textarea',
  ];
  for (const sel of selectors) {
    const el = document.querySelector(sel);
    if (!el || el.offsetParent === null) continue;
    el.focus();
    if (el.tagName === 'TEXTAREA' || el.tagName === 'INPUT') {
      const proto = Object.getOwnPropertyDescriptor(window.HTMLTextAreaElement.prototype, 'value');
      if (proto?.set) proto.set.call(el, text);
      else el.value = text;
      el.dispatchEvent(new Event('input', { bubbles: true }));
      return true;
    }
    if (el.isContentEditable) {
      const selObj = window.getSelection();
      if (selObj) {
        const range = document.createRange();
        range.selectNodeContents(el);
        selObj.removeAllRanges();
        selObj.addRange(range);
      }
      const inserted = typeof document.execCommand === 'function' && document.execCommand('insertText', false, text);
      if (!inserted) {
        el.textContent = text;
        el.dispatchEvent(new InputEvent('input', { bubbles: true, inputType: 'insertText', data: text }));
      }
      return true;
    }
  }
  return false;
}

function renderRecentArtifacts(imageArtifacts = []) {
  const container = document.getElementById('recent-artifacts-list');
  container.textContent = '';
  if (!imageArtifacts.length) {
    container.textContent = 'No recent screenshot artifacts yet.';
    return;
  }
  const label = document.createElement('div');
  label.textContent = 'Recent screenshots (click to attach):';
  label.style.margin = '4px 0';
  container.appendChild(label);

  const row = document.createElement('div');
  row.className = 'row';
  for (const art of imageArtifacts) {
    const btn = document.createElement('button');
    btn.className = 'secondary mini';
    btn.textContent = art.id + ': ' + (art.filename || 'capture.png');
    btn.addEventListener('click', () => {
      const fb = document.getElementById('scan-feedback');
      fb.textContent = 'Attaching ' + art.id + ' to active chat...';
      chrome.runtime.sendMessage({ type: 'ATTACH_WORKSPACE_FILE', artifactId: art.id }, (resp) => {
        fb.textContent = resp?.ok
          ? (resp.delivered ? 'Attached ' + art.filename + ' to active Web LLM chat!' : 'Prepared ' + art.filename + ' (open an LLM chat tab to deliver).')
          : 'Attach error: ' + (resp?.error || 'failed');
        render();
      });
    });
    row.appendChild(btn);
  }
  container.appendChild(row);
}

async function render() {
  const extEl = document.getElementById('ext-id');
  const statusEl = document.getElementById('daemon-status');
  const fixBox = document.getElementById('origin-fix-box');
  const fixCmd = document.getElementById('origin-fix-cmd');
  const queueEl = document.getElementById('queue');
  const approveAllBtn = document.getElementById('approve-all-btn');
  const resultSection = document.getElementById('result-section');
  const lastResultPre = document.getElementById('last-result');
  const previewEl = document.getElementById('last-attachment-preview');
  const actBtn = document.getElementById('mode-act-btn');
  const planBtn = document.getElementById('mode-plan-btn');

  chrome.runtime.sendMessage({ type: 'GET_CATALOG' }, (catRes) => {
    if (catRes?.ok && Array.isArray(catRes.catalog?.toolNames) && catRes.catalog.toolNames.length) {
      KNOWN_TOOLS = catRes.catalog.toolNames;
    }
  });

  chrome.runtime.sendMessage({ type: 'CHECK_HEALTH' }, (res) => {
    const extOrigin = res?.extensionOrigin || chrome.runtime.getURL('').replace(/\/$/, '');
    extEl.textContent = 'Extension Origin: ' + extOrigin;
    if (res?.ok) {
      fixBox.style.display = 'none';
      const cacheInfo = res.health.cache
        ? ' · cache ' + res.health.cache.hitRate + '% (~' + res.health.cache.approxTokensSaved + ' tok saved)'
        : '';
      const procsInfo = res.health.activeProcesses ? ' · ' + res.health.activeProcesses + ' bg proc' : '';
      statusEl.textContent =
        'Connected v' + (res.health.version || '3.0') + ' (' + res.health.tools + ' tools · ' +
        res.health.checkpoints + ' checkpoints · ' + res.health.mode.toUpperCase() + ' mode' + procsInfo + cacheInfo + ')\n' + res.health.workspace;
      statusEl.style.borderColor = '#059669';
      actBtn.className = res.health.mode === 'act' ? 'act' : 'secondary';
      planBtn.className = res.health.mode === 'plan' ? 'plan' : 'secondary';

      const wsInput = document.getElementById('workspace-path-input');
      if (!wsInput.value) wsInput.value = res.health.workspace || '';
      const wsSelect = document.getElementById('recent-workspaces-select');
      wsSelect.textContent = '';
      for (const ws of res.health.recentWorkspaces || [res.health.workspace]) {
        const opt = document.createElement('option');
        opt.value = ws;
        opt.textContent = ws;
        if (ws === res.health.workspace) opt.selected = true;
        wsSelect.appendChild(opt);
      }
      renderRecentArtifacts(res.health.imageArtifacts || []);
    } else if (res?.status === 403) {
      statusEl.textContent = 'HTTP 403 Forbidden Origin — Daemon rejected ' + extOrigin;
      statusEl.style.borderColor = '#f59e0b';
      fixBox.style.display = 'block';
      fixCmd.textContent = 'MCP_ALLOWED_ORIGIN="' + extOrigin + '" node agybridge-mcp-daemon.mjs';
    } else {
      fixBox.style.display = 'none';
      statusEl.textContent = 'Daemon offline — run bash start-mac-linux.sh (Origin: ' + extOrigin + ')';
      statusEl.style.borderColor = '#be123c';
    }
  });

  chrome.runtime.sendMessage({ type: 'GET_STATE' }, (state) => {
    const settings = state?.settings || {};
    document.getElementById('opt-autonomy-mode').value = settings.autonomyMode || 'full_auto';
    document.getElementById('opt-auto-bootstrap').checked = settings.autoBootstrap !== false;
    document.getElementById('opt-auto-submit').checked = settings.autoSubmit !== false;
    document.getElementById('opt-auto-pop').checked = settings.autoPopApprovals !== false;
    document.getElementById('cfg-daemon-url').value = settings.daemonUrl || 'http://127.0.0.1:3100/mcp';
    document.getElementById('cfg-auth-token').value = settings.authToken || '';

    const pendingApprovals = state?.pendingApprovals || [];
    const actionableCount = pendingApprovals.filter((p) => !p.isUserQuestion).length;
    approveAllBtn.style.display = actionableCount >= 2 ? 'inline-block' : 'none';
    approveAllBtn.textContent = 'Approve All (' + actionableCount + ')';

    const lastResultText = state?.lastResultText || '';
    const lastAttachments = state?.lastAttachments || [];
    queueEl.textContent = '';

    if (pendingApprovals.length === 0) {
      const empty = document.createElement('p');
      empty.className = 'hint';
      empty.textContent = 'No pending approvals. Autopilot runs automatically on ChatGPT, Claude, AI Studio, Gemini, DeepSeek, Grok, Perplexity & Qwen.';
      queueEl.appendChild(empty);
    } else {
      for (const item of pendingApprovals) {
        const card = document.createElement('div');
        card.className = 'card';

        if (item.isUserQuestion) {
          const title = document.createElement('div');
          title.style.fontWeight = '600';
          title.style.fontSize = '12px';
          title.textContent = 'AI Question (ask_user)';

          const qText = document.createElement('p');
          qText.style.fontSize = '12px';
          qText.style.margin = '6px 0';
          qText.textContent = item.question;

          const input = document.createElement('input');
          input.type = 'text';
          input.placeholder = 'Type answer or pick an option below...';

          const optsRow = document.createElement('div');
          optsRow.className = 'row';
          const submitAnswer = (ans) => {
            chrome.runtime.sendMessage({ type: 'APPROVE_PENDING', item, userResponse: ans }, (resp) => {
              if (IS_APPROVAL_POPUP && resp?.remainingCount === 0) setTimeout(() => window.close(), 350);
              else render();
            });
          };

          for (const opt of item.options || []) {
            const btn = document.createElement('button');
            btn.className = 'secondary';
            btn.textContent = opt;
            btn.addEventListener('click', () => submitAnswer(opt));
            optsRow.appendChild(btn);
          }

          const sendBtn = document.createElement('button');
          sendBtn.className = 'primary';
          sendBtn.textContent = 'Send Answer';
          sendBtn.addEventListener('click', () => submitAnswer(input.value || item.options?.[0] || 'Confirmed'));

          card.append(title, qText, optsRow, input, sendBtn);
          queueEl.appendChild(card);
          continue;
        }

        const title = document.createElement('div');
        title.style.fontWeight = '600';
        title.style.fontSize = '12px';
        title.textContent = item.toolName + ' (' + item.ruleId + ')';

        const pre = document.createElement('pre');
        pre.textContent = JSON.stringify(item.args, null, 2);

        const approveBtn = document.createElement('button');
        approveBtn.className = 'primary';
        approveBtn.textContent = 'Approve & Send to Chat';
        approveBtn.addEventListener('click', () => {
          approveBtn.disabled = true;
          approveBtn.textContent = 'Running...';
          chrome.runtime.sendMessage({ type: 'APPROVE_PENDING', item }, (resp) => {
            const fb = document.getElementById('scan-feedback');
            if (!resp?.ok) {
              fb.textContent = 'Error: ' + (resp?.error || 'Execution failed');
              render();
              return;
            }
            fb.textContent = resp.delivered
              ? 'Executed ' + item.toolName + ' & sent result back to chat!'
              : 'Executed ' + item.toolName + ' — click Insert Into Chat Box below.';
            if (IS_APPROVAL_POPUP && resp.remainingCount === 0) {
              setTimeout(() => window.close(), 450);
            } else {
              render();
            }
          });
        });

        const denyBtn = document.createElement('button');
        denyBtn.className = 'deny';
        denyBtn.textContent = 'Deny';
        denyBtn.addEventListener('click', () => {
          chrome.runtime.sendMessage({ type: 'DENY_PENDING', callId: item.callId, sig: item.sig }, (resp) => {
            if (IS_APPROVAL_POPUP && resp?.remainingCount === 0) window.close();
            else render();
          });
        });

        card.append(title, pre, approveBtn, denyBtn);
        queueEl.appendChild(card);
      }
    }

    previewEl.textContent = '';
    for (const att of lastAttachments) {
      if (att?.mimeType?.startsWith('image/') && att.base64) {
        const img = document.createElement('img');
        img.className = 'thumb';
        img.alt = att.filename || 'attachment';
        img.src = 'data:' + att.mimeType + ';base64,' + att.base64;
        previewEl.appendChild(img);
      }
    }

    if (lastResultText || lastAttachments.length) {
      resultSection.style.display = 'block';
      lastResultPre.textContent = lastResultText || '(attachment ready)';
    }
  });
}

function saveSettings() {
  chrome.runtime.sendMessage({
    type: 'SET_SETTINGS',
    settings: {
      autonomyMode: document.getElementById('opt-autonomy-mode').value,
      autoBootstrap: document.getElementById('opt-auto-bootstrap').checked,
      autoSubmit: document.getElementById('opt-auto-submit').checked,
      autoPopApprovals: document.getElementById('opt-auto-pop').checked,
    },
  });
}

document.getElementById('opt-autonomy-mode').addEventListener('change', saveSettings);
document.getElementById('opt-auto-bootstrap').addEventListener('change', saveSettings);
document.getElementById('opt-auto-submit').addEventListener('change', saveSettings);
document.getElementById('opt-auto-pop').addEventListener('change', saveSettings);

document.getElementById('save-daemon-cfg').addEventListener('click', () => {
  chrome.runtime.sendMessage(
    {
      type: 'SET_SETTINGS',
      settings: {
        daemonUrl: document.getElementById('cfg-daemon-url').value.trim(),
        authToken: document.getElementById('cfg-auth-token').value.trim(),
      },
    },
    () => render()
  );
});

document.getElementById('copy-fix-btn').addEventListener('click', async () => {
  await navigator.clipboard.writeText(document.getElementById('origin-fix-cmd').textContent || '');
  document.getElementById('copy-fix-btn').textContent = 'Copied!';
  setTimeout(() => { document.getElementById('copy-fix-btn').textContent = 'Copy Fix Command'; }, 1500);
});

document.getElementById('approve-all-btn').addEventListener('click', () => {
  const btn = document.getElementById('approve-all-btn');
  btn.disabled = true;
  btn.textContent = 'Running...';
  chrome.runtime.sendMessage({ type: 'APPROVE_ALL_PENDING' }, (resp) => {
    btn.disabled = false;
    document.getElementById('scan-feedback').textContent = resp?.ok
      ? 'Approved ' + resp.executed + ' item(s).'
      : 'Bulk approve error: ' + (resp?.error || 'failed');
    if (IS_APPROVAL_POPUP && resp?.remainingCount === 0) setTimeout(() => window.close(), 450);
    else render();
  });
});

document.getElementById('recent-workspaces-select').addEventListener('change', (e) => {
  document.getElementById('workspace-path-input').value = e.target.value;
});

document.getElementById('switch-workspace-btn').addEventListener('click', () => {
  const target = document.getElementById('workspace-path-input').value.trim();
  const fb = document.getElementById('scan-feedback');
  if (!target) { fb.textContent = 'Enter a workspace folder path.'; return; }
  chrome.runtime.sendMessage({ type: 'SWITCH_WORKSPACE', path: target }, (resp) => {
    fb.textContent = resp?.ok ? 'Switched workspace -> ' + resp.workspace : 'Workspace error: ' + (resp?.error || 'failed');
    render();
  });
});

document.getElementById('attach-file-btn').addEventListener('click', () => {
  const relPath = document.getElementById('attach-path-input').value.trim();
  const fb = document.getElementById('scan-feedback');
  if (!relPath) { fb.textContent = 'Enter a workspace-relative file path to attach.'; return; }
  chrome.runtime.sendMessage({ type: 'ATTACH_WORKSPACE_FILE', path: relPath }, (resp) => {
    fb.textContent = resp?.ok
      ? (resp.delivered ? 'Attached ' + resp.attachment.filename + ' into active chat!' : 'Prepared ' + resp.attachment.filename)
      : 'Attach error: ' + (resp?.error || 'failed');
    render();
  });
});

document.getElementById('checkpoints-panel').addEventListener('toggle', (e) => {
  if (!e.target.open) return;
  const listEl = document.getElementById('checkpoints-list');
  listEl.textContent = 'Loading...';
  chrome.runtime.sendMessage({ type: 'LIST_CHECKPOINTS' }, (resp) => {
    if (!resp?.ok) { listEl.textContent = 'Could not load checkpoints: ' + (resp?.error || 'offline'); return; }
    const cps = resp.checkpoints || [];
    if (!cps.length) { listEl.textContent = 'No checkpoints yet.'; return; }
    listEl.textContent = '';
    for (const cp of cps.slice(0, 8)) {
      const row = document.createElement('div');
      row.className = 'cp-row';
      const label = document.createElement('span');
      label.textContent = cp.id + ': ' + cp.label;
      const btn = document.createElement('button');
      btn.className = 'secondary mini';
      btn.textContent = 'Rewind';
      btn.addEventListener('click', () => {
        chrome.runtime.sendMessage({ type: 'REWIND_CHECKPOINT', checkpointId: cp.id, force: true }, (r) => {
          document.getElementById('scan-feedback').textContent = r?.message || r?.error || 'Rewound';
          render();
        });
      });
      row.append(label, btn);
      listEl.appendChild(row);
    }
  });
});

document.getElementById('processes-panel').addEventListener('toggle', (e) => {
  if (!e.target.open) return;
  const listEl = document.getElementById('processes-list');
  listEl.textContent = 'Loading...';
  chrome.runtime.sendMessage({ type: 'GET_PROCESSES' }, (resp) => {
    if (!resp?.ok) { listEl.textContent = 'Could not load processes: ' + (resp?.error || 'offline'); return; }
    const procs = resp.processes || [];
    if (!procs.length) { listEl.textContent = 'No commands run in this session.'; return; }
    listEl.textContent = '';
    for (const p of procs.slice(0, 10)) {
      const row = document.createElement('div');
      row.className = 'cp-row';
      const label = document.createElement('span');
      label.textContent = p.id + ' [' + p.status + '] ' + (p.command || '').slice(0, 38);
      row.appendChild(label);
      if (p.status === 'running') {
        const killBtn = document.createElement('button');
        killBtn.className = 'deny mini';
        killBtn.textContent = 'Kill';
        killBtn.addEventListener('click', () => {
          chrome.runtime.sendMessage({ type: 'KILL_PROCESS', processId: p.id }, (r) => {
            document.getElementById('scan-feedback').textContent = r?.message || r?.error || 'Killed';
            render();
          });
        });
        row.appendChild(killBtn);
      }
      listEl.appendChild(row);
    }
  });
});

document.getElementById('audit-panel').addEventListener('toggle', (e) => {
  if (!e.target.open) return;
  const listEl = document.getElementById('audit-list');
  listEl.textContent = 'Loading...';
  chrome.runtime.sendMessage({ type: 'GET_AUDIT', limit: 20 }, (resp) => {
    if (!resp?.ok) { listEl.textContent = 'Could not load audit log: ' + (resp?.error || 'offline'); return; }
    const entries = resp.entries || [];
    if (!entries.length) { listEl.textContent = 'No audit entries yet.'; return; }
    listEl.textContent = '';
    for (const ent of entries) {
      const row = document.createElement('div');
      row.className = 'cp-row';
      const txt = document.createElement('span');
      txt.textContent = ent.tool + ' · ' + ent.decision + (ent.isError ? ' (ERR)' : '') + ' · ' + ent.durationMs + 'ms';
      row.appendChild(txt);
      listEl.appendChild(row);
    }
  });
});

async function runTabScan(forceLatest = false) {
  const fb = document.getElementById('scan-feedback');
  fb.textContent = forceLatest ? 'Re-running latest tool call on active tab...' : 'Scanning active chat tab...';
  try {
    const tabs = await chrome.tabs.query({ active: true, currentWindow: true });
    const tabId = tabs?.[0]?.id;
    if (!tabId) { fb.textContent = 'No active tab found.'; return; }
    const results = await chrome.scripting.executeScript({
      target: { tabId },
      func: scanActiveTabInPage,
      args: [KNOWN_TOOLS],
    });
    const envelopes = results?.[0]?.result || [];
    if (envelopes.length === 0) {
      fb.textContent = 'No assistant agybridge-mcp tool calls found on this page yet.';
      return;
    }
    chrome.runtime.sendMessage({ type: 'ENVELOPES_BATCH', envelopes, forceLatest, sourceTabId: tabId }, (resp) => {
      if (resp?.errors?.length) {
        fb.textContent = 'Error: ' + resp.errors.join('; ');
      } else if (resp?.accepted) {
        fb.textContent = 'Dispatched ' + envelopes.length + ' call(s) to daemon — watch chat HUD for live result.';
      }
      setTimeout(render, 500);
    });
  } catch (err) {
    fb.textContent = 'Scan error: ' + err.message;
  }
}

document.getElementById('scan-tab-btn').addEventListener('click', () => runTabScan(false));
document.getElementById('rerun-latest-btn').addEventListener('click', () => runTabScan(true));

document.getElementById('mode-act-btn').addEventListener('click', () => {
  chrome.runtime.sendMessage({ type: 'SET_MODE', mode: 'act' }, () => render());
});

document.getElementById('mode-plan-btn').addEventListener('click', () => {
  chrome.runtime.sendMessage({ type: 'SET_MODE', mode: 'plan' }, () => render());
});

document.getElementById('refresh-btn').addEventListener('click', () => render());

document.getElementById('insert-result-btn').addEventListener('click', async () => {
  const txt = document.getElementById('last-result').textContent || '';
  const fb = document.getElementById('scan-feedback');
  try {
    const tabs = await chrome.tabs.query({ active: true, currentWindow: true });
    const tabId = tabs?.[0]?.id;
    const res = await chrome.scripting.executeScript({
      target: { tabId },
      func: injectResultIntoActivePage,
      args: [txt],
    });
    fb.textContent = res?.[0]?.result ? 'Inserted result straight into your chat box!' : 'Could not detect input box — click Copy Result instead.';
  } catch (err) {
    fb.textContent = 'Insert error: ' + err.message;
  }
});

document.getElementById('copy-result-btn').addEventListener('click', async () => {
  const txt = document.getElementById('last-result').textContent || '';
  await navigator.clipboard.writeText(txt);
  document.getElementById('copy-result-btn').textContent = 'Copied!';
  setTimeout(() => { document.getElementById('copy-result-btn').textContent = 'Copy Result'; }, 1500);
});

render();
