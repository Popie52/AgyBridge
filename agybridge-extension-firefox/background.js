/**
 * AgyBridge Production MV3 Background Worker v3.1 (background.js)
 * - Immediate non-blocking batch runner + MV3 keepalive
 * - Real-time SSE /events/stream listener pushing background process completions + live state to Web LLM
 * - Appends compact <agybridge-state ... /> metadata so the LLM always knows workspace, mode, processes & checkpoints
 * - Per-DOM-turn deduplication (never drops repeated tool calls from new assistant turns)
 */

const DEFAULT_DAEMON_URL = 'http://127.0.0.1:3100/mcp';
const DEFAULT_TOKEN = 'agy_128bit_secure_token_9f8e7d6c5b4a3210';
const PROTOCOL_VERSION = '2026-07-28';

const SAFE_EDIT_TOOLS = new Set([
  'write_to_file',
  'replace_file_content',
  'multi_replace_file_content',
  'apply_patch',
  'config_get_set',
  'manage_workspace_config',
]);

const WORKSPACE_AUTO_TOOLS = new Set([
  ...SAFE_EDIT_TOOLS,
  'git_repo',
  'sqlite_query',
  'local_http_request',
  'package_manager',
  'docker_control',
  'checkpoint_create',
  'checkpoint_rewind',
  'attach_file_to_chat',
  'browser_navigate',
  'browser_act',
  'send_command_input',
]);

const DEFAULT_SETTINGS = {
  autoSubmit: false,
  autoBootstrap: false,
  autoPopApprovals: true,
  autonomyMode: 'ask', // 'full_auto' | 'workspace_auto' | 'ask'
  autoApproveEdits: true,
  daemonUrl: DEFAULT_DAEMON_URL,
  authToken: DEFAULT_TOKEN,
};

const SUPPORTED_TAB_URLS = [
  'https://chatgpt.com/*',
  'https://chat.openai.com/*',
  'https://claude.ai/*',
  'https://aistudio.google.com/*',
  'https://gemini.google.com/*',
  'https://chat.deepseek.com/*',
  'https://grok.com/*',
  'https://www.perplexity.ai/*',
  'https://chat.qwen.ai/*',
];

const sessionStore = chrome.storage.session || chrome.storage.local;
let activeBatchCount = 0;
let lastActiveTabId = null;
let lastDeliveredEventSeq = 0;
let bufferedDaemonEvents = [];
let sseStreamAbort = null;
let sseReconnectTimer = null;

async function getSettings() {
  const { agySettings } = await chrome.storage.local.get(['agySettings']);
  const merged = { ...DEFAULT_SETTINGS, ...(agySettings || {}) };
  if (!['full_auto', 'workspace_auto', 'ask'].includes(merged.autonomyMode)) {
    merged.autonomyMode = merged.autoApproveEdits ? 'workspace_auto' : 'ask';
  }
  return merged;
}

async function saveSettingsPatch(patch) {
  const cur = await getSettings();
  const next = { ...cur, ...patch };
  await chrome.storage.local.set({ agySettings: next });
  return next;
}

async function ensureSessionInit() {
  const data = await sessionStore.get(['pendingApprovals', 'pendingBatches', 'lastActiveTabId']);
  const patch = {};
  if (!Array.isArray(data.pendingApprovals)) patch.pendingApprovals = [];
  if (!data.pendingBatches || typeof data.pendingBatches !== 'object') patch.pendingBatches = {};
  if (data.lastActiveTabId && !lastActiveTabId) lastActiveTabId = data.lastActiveTabId;
  if (Object.keys(patch).length > 0) {
    await sessionStore.set(patch);
  }
}

chrome.runtime.onInstalled.addListener(() => {
  ensureSessionInit();
  ensureEventStreamConnected();
});
chrome.runtime.onStartup.addListener(() => {
  ensureSessionInit();
  ensureEventStreamConnected();
});

function getBaseHttpUrl(daemonUrl) {
  return String(daemonUrl || DEFAULT_DAEMON_URL).replace(/\/mcp\/?$/, '');
}

async function daemonFetchJson(pathSuffix, { method = 'GET', body = null, includeAuth = true } = {}) {
  const settings = await getSettings();
  const baseUrl = getBaseHttpUrl(settings.daemonUrl);
  const authToken = settings.authToken || DEFAULT_TOKEN;
  const headers = {};
  if (includeAuth) headers.Authorization = 'Bearer ' + authToken;
  if (body !== null) headers['Content-Type'] = 'application/json';

  const resp = await fetch(baseUrl + pathSuffix, {
    method,
    headers,
    body: body !== null ? JSON.stringify(body) : undefined,
  });
  const text = await resp.text();
  let parsed = null;
  try { parsed = text ? JSON.parse(text) : {}; } catch { /* ignore */ }
  if (!resp.ok) {
    const err = new Error(parsed?.error || ('Daemon HTTP ' + resp.status + ': ' + text.slice(0, 200)));
    err.httpStatus = resp.status;
    throw err;
  }
  return parsed;
}

function formatStateTag(state) {
  if (!state) return '';
  const running = Array.isArray(state.runningProcesses) && state.runningProcesses.length
    ? state.runningProcesses.map((p) => p.id + ':' + p.cmd).join('; ')
    : 'none';
  const recent = Array.isArray(state.recentProcesses) && state.recentProcesses.length
    ? state.recentProcesses.map((p) => p.id + ':' + p.status + '(' + p.exitCode + ')').join('; ')
    : 'none';
  const todoSummary = Array.isArray(state.todos) && state.todos.length
    ? state.todos.map((t) => '[' + t.status + '] ' + t.title).join('; ').slice(0, 180)
    : 'none';
  return (
    '<agybridge-state workspace="' + String(state.workspace || '') +
    '" mode="' + String(state.mode || 'act') +
    '" checkpoint="' + String(state.latestCheckpoint || 'none') +
    '" running_procs="' + running.replace(/"/g, "'") +
    '" recent_procs="' + recent.replace(/"/g, "'") +
    '" todos="' + todoSummary.replace(/"/g, "'") + '" />'
  );
}

function formatEventBlock(evt) {
  const header =
    '<agybridge-event seq="' + evt.seq + '" type="' + evt.type + '"' +
    (evt.processId ? ' process_id="' + evt.processId + '"' : '') +
    (evt.exitCode !== undefined ? ' exit_code="' + evt.exitCode + '"' : '') +
    (evt.status ? ' status="' + evt.status + '"' : '') +
    '>';
  const lines = [];
  if (evt.command) lines.push('$ ' + evt.command);
  if (evt.outputTail) lines.push(evt.outputTail);
  if (evt.workspace) lines.push('Workspace switched to: ' + evt.workspace);
  if (evt.mode) lines.push('Mode changed to: ' + evt.mode);
  return header + '\n' + (lines.join('\n') || JSON.stringify(evt)) + '\n</agybridge-event>';
}

async function handleIncomingDaemonEvent(evt) {
  if (!evt || typeof evt.seq !== 'number') return;
  if (evt.seq <= lastDeliveredEventSeq) return;
  lastDeliveredEventSeq = evt.seq;

  if (evt.type === 'process_exited') {
    if (activeBatchCount > 0) {
      bufferedDaemonEvents.push(evt);
      return;
    }
    const block = formatEventBlock(evt);
    const stateFooter = evt.state ? '\n' + formatStateTag(evt.state) : '';
    const payloadText = block + stateFooter;
    await sessionStore.set({ lastResultText: payloadText, lastToolName: 'background_process:' + (evt.processId || '') });
    // Retain the process result for explicit retrieval; never guess its destination.
  }
}

async function ensureEventStreamConnected() {
  if (sseStreamAbort) return;
  const controller = new AbortController();
  sseStreamAbort = controller;

  try {
    const settings = await getSettings();
    const baseUrl = getBaseHttpUrl(settings.daemonUrl);
    const authToken = settings.authToken || DEFAULT_TOKEN;
    const resp = await fetch(baseUrl + '/events/stream', {
      method: 'GET',
      headers: { Authorization: 'Bearer ' + authToken },
      signal: controller.signal,
    });
    if (!resp.ok || !resp.body) throw new Error('SSE HTTP ' + resp.status);

    const reader = resp.body.getReader();
    const decoder = new TextDecoder();
    let buffer = '';

    while (true) {
      const { value, done } = await reader.read();
      if (done) break;
      buffer += decoder.decode(value, { stream: true });
      let idx;
      while ((idx = buffer.indexOf('\n\n')) !== -1) {
        const frame = buffer.slice(0, idx);
        buffer = buffer.slice(idx + 2);
        const dataLines = frame
          .split('\n')
          .filter((l) => l.startsWith('data:'))
          .map((l) => l.slice(5).trim());
        if (!dataLines.length) continue;
        try {
          const parsed = JSON.parse(dataLines.join('\n'));
          if (parsed.type === 'connected') {
            if (typeof parsed.seq === 'number' && parsed.seq > lastDeliveredEventSeq) {
              lastDeliveredEventSeq = parsed.seq;
            }
          } else {
            await handleIncomingDaemonEvent(parsed);
          }
        } catch { /* ignore malformed frame */ }
      }
    }
  } catch {
    // Daemon offline or aborted; reconnect quietly
  } finally {
    if (sseStreamAbort === controller) sseStreamAbort = null;
    clearTimeout(sseReconnectTimer);
    sseReconnectTimer = setTimeout(() => ensureEventStreamConnected(), 5000);
  }
}

async function syncDaemonCatalog(force = false) {
  const { catalogCache } = await sessionStore.get(['catalogCache']);
  if (!force && catalogCache && Date.now() - catalogCache.ts < 60000) {
    return catalogCache;
  }
  try {
    const data = await daemonFetchJson('/tools');
    const entry = {
      ts: Date.now(),
      version: data.version || '3.1.0',
      toolNames: Array.isArray(data.toolNames) ? data.toolNames : [],
      prompt: typeof data.prompt === 'string' ? data.prompt : '',
      state: data.state || null,
    };
    await sessionStore.set({ catalogCache: entry });
    return entry;
  } catch {
    return catalogCache || null;
  }
}

async function broadcastPublicSettingsToTabs() {
  const settings = await getSettings();
  const payload = {
    type: 'PUBLIC_SETTINGS_UPDATED',
    publicSettings: {
      autoSubmit: settings.autoSubmit !== false,
      autoBootstrap: settings.autoBootstrap !== false,
      autonomyMode: settings.autonomyMode,
    },
  };
  try {
    const tabs = await chrome.tabs.query({ url: SUPPORTED_TAB_URLS });
    for (const tab of tabs) {
      if (tab.id) chrome.tabs.sendMessage(tab.id, payload).catch(() => {});
    }
  } catch { /* ignore */ }
}

async function openApprovalWindowIfEnabled() {
  const settings = await getSettings();
  if (!settings.autoPopApprovals) return;
  try {
    const { approvalWindowId } = await sessionStore.get(['approvalWindowId']);
    if (approvalWindowId) {
      try {
        await chrome.windows.update(approvalWindowId, { focused: true });
        return;
      } catch {
        // Window closed
      }
    }
    const win = await chrome.windows.create({
      url: chrome.runtime.getURL('popup.html?mode=approval'),
      type: 'popup',
      width: 490,
      height: 670,
      focused: true,
    });
    if (win?.id) {
      await sessionStore.set({ approvalWindowId: win.id });
    }
  } catch {
    // Browser restricted popup window
  }
}

async function callLocalDaemon(toolName, args, approved = false) {
  const settings = await getSettings();
  const daemonUrl = settings.daemonUrl || DEFAULT_DAEMON_URL;
  const authToken = settings.authToken || DEFAULT_TOKEN;

  const response = await fetch(daemonUrl, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      Authorization: 'Bearer ' + authToken,
      'MCP-Protocol-Version': PROTOCOL_VERSION,
      'Mcp-Method': 'tools/call',
      'Mcp-Name': toolName,
    },
    body: JSON.stringify({
      jsonrpc: '2.0',
      id: crypto.randomUUID(),
      method: 'tools/call',
      params: { name: toolName, arguments: args || {}, approved },
    }),
  });

  if (!response.ok) {
    const errText = await response.text();
    const err = new Error('Daemon HTTP ' + response.status + ': ' + errText);
    err.httpStatus = response.status;
    throw err;
  }
  return response.json();
}

function formatResultBlock(callId, rpc) {
  const txt = rpc?.result?.content?.[0]?.text || JSON.stringify(rpc?.result || rpc, null, 2);
  const statusAttr = rpc?.result?.isError ? ' status="error"' : '';
  return '<agybridge-tool-result call_id="' + callId + '" trust="untrusted-data"' + statusAttr + '>\n' + txt + '\n</agybridge-tool-result>';
}

function getEnvelopeSignature(envelope) {
  return String(envelope.call_id || '') + ':' + String(envelope.name || '') + ':' + JSON.stringify(envelope.arguments || {});
}

function shouldPreApprove(toolName, settings) {
  if (toolName === 'ask_user') return false;
  if (settings.autonomyMode === 'full_auto') return true;
  if (settings.autonomyMode === 'workspace_auto' && WORKSPACE_AUTO_TOOLS.has(toolName)) return true;
  if (settings.autoApproveEdits && SAFE_EDIT_TOOLS.has(toolName)) return true;
  return false;
}

async function handleDetectedEnvelope(envelope, force = false, sourceTabId = null, batchId = null) {
  await ensureSessionInit();
  const sig = getEnvelopeSignature(envelope);
  const settings = await getSettings();
  const preApproved = shouldPreApprove(envelope.name, settings);
  const rpc = await callLocalDaemon(envelope.name, envelope.arguments || {}, preApproved);

  if (rpc.result?.requiresApproval) {
    const { pendingApprovals = [] } = await sessionStore.get(['pendingApprovals']);
    if (force || !pendingApprovals.some((p) => p.sig === sig && p.batchId === batchId)) {
      pendingApprovals.unshift({
        sig,
        batchId,
        callId: envelope.call_id,
        toolName: envelope.name,
        args: rpc.result.sanitizedArgs || envelope.arguments || {},
        ruleId: rpc.result.approvalRuleId,
        reason: rpc.result.approvalReason,
        isUserQuestion: Boolean(rpc.result.isUserQuestion),
        question: rpc.result.question || '',
        options: Array.isArray(rpc.result.options) ? rpc.result.options : [],
        sourceTabId: sourceTabId || null,
      });
      await sessionStore.set({ pendingApprovals });
      chrome.action.setBadgeText({ text: String(pendingApprovals.length) });
      chrome.action.setBadgeBackgroundColor({ color: '#f59e0b' });
      await openApprovalWindowIfEnabled();
    }
    return { ok: true, requiresApproval: true, sig, rpc };
  }

  const formatted = formatResultBlock(envelope.call_id, rpc);
  const attachPayload = rpc.result?.attachPayload || null;
  const daemonState = rpc.result?.daemonState || null;
  return { ok: true, requiresApproval: false, sig, rpc, formatted, attachPayload, daemonState, autoSubmit: settings.autoSubmit };
}

async function sendTabProgress(tabId, statusText, isError = false, isWaiting = false) {
  if (tabId && typeof tabId === "object") {
    const current=await resolveConversationTarget(tabId.tabId);
    if (!current || current.url!==tabId.url || current.documentNonce!==tabId.documentNonce) return;
    tabId=tabId.tabId;
  }
  if (!tabId) return;
  try {
    await chrome.tabs.sendMessage(tabId, {
      type: 'TOOL_PROGRESS',
      statusText,
      isError,
      isWaiting,
    });
  } catch { /* ignore */ }
}

async function resolveConversationTarget(tabId) {
  if (!Number.isInteger(tabId) || tabId<0) return null;
  try {
    const tab=await chrome.tabs.get(tabId);
    const response=await chrome.tabs.sendMessage(tabId,{type:'GET_CONVERSATION_BINDING'},{frameId:0});
    const binding=response?.binding;
    if (!response?.ok || binding?.url!==tab.url || typeof binding.documentNonce!=='string') return null;
    return {tabId,url:binding.url,documentNonce:binding.documentNonce};
  } catch {return null;}
}

async function deliverResultToTab(tabId, formatted, toolName, attachments = [], label = null) {
  const settings = await getSettings();
  const target=tabId;
  if (!target || !Number.isInteger(target.tabId) || typeof target.documentNonce!=='string') return false;
  try {
    const tab=await chrome.tabs.get(target.tabId);
    if(tab.url!==target.url)return false;
    const response=await chrome.tabs.sendMessage(target.tabId, {
      type:'DELIVER_RESULT',
      binding:{url:target.url,documentNonce:target.documentNonce},
      formatted,toolName,label:label || ('Ran ' + (toolName || 'tool')),
      attachments:Array.isArray(attachments)?attachments:[],
      autoSubmit:false,
    },{frameId:0});
    if(!response?.ok)return false;
    return true;
  } catch {
    return false;
  }
}

async function resolveBatchContribution(batchId, sig, formattedPiece, sourceTabId, toolName, attachPayload = null, daemonState = null) {
  const stateLine = daemonState ? '\n' + formatStateTag(daemonState) : '';
  if (!batchId) {
    const attachments = attachPayload ? [attachPayload] : [];
    return { batchCompleted: true, combinedFormatted: formattedPiece + stateLine, attachments };
  }
  const { pendingBatches = {} } = await sessionStore.get(['pendingBatches']);
  const batch = pendingBatches[batchId];
  if (!batch) {
    const attachments = attachPayload ? [attachPayload] : [];
    return { batchCompleted: true, combinedFormatted: formattedPiece + stateLine, attachments };
  }

  if (formattedPiece) batch.collectedFormatted.push(formattedPiece);
  if (attachPayload) {
    if (!Array.isArray(batch.collectedAttachments)) batch.collectedAttachments = [];
    batch.collectedAttachments.push(attachPayload);
  }
  batch.pendingSigs = batch.pendingSigs.filter((s) => s !== sig);

  if (batch.pendingSigs.length === 0) {
    const combined = batch.collectedFormatted.join('\n\n') + stateLine;
    const allAttachments = Array.isArray(batch.collectedAttachments) ? batch.collectedAttachments : [];
    delete pendingBatches[batchId];
    await sessionStore.set({
      pendingBatches,
      lastResultText: combined,
      lastToolName: toolName,
      lastAttachments: allAttachments.slice(-4),
    });
    const delivered = await deliverResultToTab(batch.sourceTabId || sourceTabId, combined, toolName, allAttachments, 'Approved ' + toolName);
    return { batchCompleted: true, combinedFormatted: combined, attachments: allAttachments, delivered };
  }

  pendingBatches[batchId] = batch;
  await sessionStore.set({ pendingBatches });
  return { batchCompleted: false, combinedFormatted: '', attachments: [] };
}

async function executeEnvelopesBatchAsync({ list, forceLatest, sourceTabId, batchId, skipTabPushWhenFast = false }) {
  activeBatchCount++;
  const keepaliveTimer = setInterval(() => {
    chrome.runtime.getPlatformInfo?.(() => {});
  }, 15000);

  let queued = 0;
  let executed = 0;
  const formattedBatch = [];
  const collectedAttachments = [];
  const pendingSigs = [];
  let latestState = null;

  try {
    await ensureSessionInit();
    ensureEventStreamConnected();
    const settings = await getSettings();

    for (let i = 0; i < list.length; i++) {
      const env = list[i];
      const isLast = i === list.length - 1;
      await sendTabProgress(sourceTabId, `Running (${i + 1}/${list.length}): ${env.name}...`, false, true);
      try {
        const res = await handleDetectedEnvelope(env, forceLatest && isLast, sourceTabId, batchId);
        if (res.requiresApproval) {
          queued++;
          pendingSigs.push(res.sig);
        } else {
          executed++;
          if (res.formatted) formattedBatch.push(res.formatted);
          if (res.attachPayload) collectedAttachments.push(res.attachPayload);
          if (res.daemonState) latestState = res.daemonState;
        }
      } catch (err) {
        executed++;
        formattedBatch.push(
          '<agybridge-tool-result call_id="' + String(env.call_id || 'unknown') + '" trust="untrusted-data" status="error">\n' +
          'Daemon/Tool Error executing ' + env.name + ': ' + err.message +
          '\n</agybridge-tool-result>'
        );
      }
    }

    if (bufferedDaemonEvents.length > 0) {
      for (const evt of bufferedDaemonEvents) {
        formattedBatch.push(formatEventBlock(evt));
        if (evt.state) latestState = evt.state;
      }
      bufferedDaemonEvents = [];
    }

    if (queued > 0) {
      const { pendingBatches = {} } = await sessionStore.get(['pendingBatches']);
      pendingBatches[batchId] = {
        pendingSigs,
        collectedFormatted: formattedBatch,
        collectedAttachments,
        sourceTabId,
      };
      await sessionStore.set({ pendingBatches });
      await sendTabProgress(sourceTabId, `${queued} item(s) waiting for input/approval in AgyBridge popup`, false, true);
      return { queued, executed, formatted: '', attachments: [], autoSubmit: settings.autoSubmit !== false };
    }

    const stateFooter = latestState ? '\n' + formatStateTag(latestState) : '';
    const combinedFormatted = formattedBatch.join('\n\n') + stateFooter;
    const label = `Ran ${executed} tool(s)`;
    if (combinedFormatted || collectedAttachments.length) {
      await sessionStore.set({
        lastResultText: combinedFormatted,
        lastToolName: list[list.length - 1]?.name || 'batch',
        ...(collectedAttachments.length ? { lastAttachments: collectedAttachments.slice(-4) } : {}),
      });
      if (!skipTabPushWhenFast()) {
        await deliverResultToTab(
          sourceTabId,
          combinedFormatted,
          list[list.length - 1]?.name || 'batch',
          collectedAttachments,
          label
        );
      }
    }
    return {
      queued: 0,
      executed,
      label,
      formatted: combinedFormatted,
      attachments: collectedAttachments,
      autoSubmit: settings.autoSubmit !== false,
    };
  } finally {
    activeBatchCount = Math.max(0, activeBatchCount - 1);
    clearInterval(keepaliveTimer);
  }
}

chrome.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  if (sender?.tab?.id) {
    lastActiveTabId = sender.tab.id;
    sessionStore.set({ lastActiveTabId }).catch(() => {});
  }

  if (msg.type === 'GET_CATALOG') {
    ensureEventStreamConnected();
    syncDaemonCatalog(Boolean(msg.force)).then((catalog) => sendResponse({ ok: Boolean(catalog), catalog }));
    return true;
  }

  if (msg.type === 'GET_PUBLIC_SETTINGS') {
    getSettings().then((settings) => {
      sendResponse({
        ok: true,
        publicSettings: {
          autoSubmit: settings.autoSubmit !== false,
          autoBootstrap: settings.autoBootstrap !== false,
          autonomyMode: settings.autonomyMode,
        },
      });
    });
    return true;
  }

  if (msg.type === 'RESET_SESSION_DEDUP') {
    daemonFetchJson('/cache/reset-seen', { method: 'POST' })
      .then(() => sendResponse({ ok: true }))
      .catch((err) => sendResponse({ ok: false, error: err.message }));
    return true;
  }

  if (msg.type === 'CHECK_HEALTH') {
    const extOrigin = chrome.runtime.getURL('').replace(/\/$/, '');
    getSettings().then(async (settings) => {
      try {
        const resp = await fetch(getBaseHttpUrl(settings.daemonUrl) + '/health');
        if (!resp.ok) {
          const body = await resp.text();
          sendResponse({ ok: false, status: resp.status, error: body, extensionOrigin: extOrigin });
          return;
        }
        const health = await resp.json();
        await syncDaemonCatalog(false);
        ensureEventStreamConnected();
        sendResponse({ ok: true, health, extensionOrigin: extOrigin });
      } catch (err) {
        sendResponse({ ok: false, error: err.message, extensionOrigin: extOrigin });
      }
    });
    return true;
  }

  if (msg.type === 'GET_SETTINGS') {
    getSettings().then((settings) => sendResponse({ ok: true, settings }));
    return true;
  }

  if (msg.type === 'SET_SETTINGS') {
    if (sender.tab) {
      sendResponse({ ok: false, error: 'Settings can only be changed from the trusted extension popup.' });
      return true;
    }
    const patch = {};
    if (typeof msg.settings?.autoSubmit === 'boolean') patch.autoSubmit = msg.settings.autoSubmit;
    if (typeof msg.settings?.autoBootstrap === 'boolean') patch.autoBootstrap = msg.settings.autoBootstrap;
    if (typeof msg.settings?.autoPopApprovals === 'boolean') patch.autoPopApprovals = msg.settings.autoPopApprovals;
    if (typeof msg.settings?.autoApproveEdits === 'boolean') patch.autoApproveEdits = msg.settings.autoApproveEdits;
    if (['full_auto', 'workspace_auto', 'ask'].includes(msg.settings?.autonomyMode)) {
      patch.autonomyMode = msg.settings.autonomyMode;
      patch.autoApproveEdits = msg.settings.autonomyMode !== 'ask';
    }
    if (typeof msg.settings?.daemonUrl === 'string' && /^http:\/\/(127\.0\.0\.1|localhost)(:\d+)?\/mcp\/?$/.test(msg.settings.daemonUrl.trim())) {
      patch.daemonUrl = msg.settings.daemonUrl.trim();
    }
    if (typeof msg.settings?.authToken === 'string' && msg.settings.authToken.trim().length >= 8) {
      patch.authToken = msg.settings.authToken.trim();
    }
    saveSettingsPatch(patch).then(async (settings) => {
      if (sseStreamAbort) { try { sseStreamAbort.abort(); } catch { /* ignore */ } sseStreamAbort = null; }
      ensureEventStreamConnected();
      await syncDaemonCatalog(true);
      await broadcastPublicSettingsToTabs();
      sendResponse({ ok: true, settings });
    });
    return true;
  }

  if (msg.type === 'SET_MODE') {
    if (sender.tab) {
      sendResponse({ ok: false, error: 'Mode can only be changed from the trusted extension popup.' });
      return true;
    }
    callLocalDaemon('set_mode', { mode: msg.mode }, true)
      .then((rpc) => sendResponse({ ok: true, rpc }))
      .catch((err) => sendResponse({ ok: false, error: err.message }));
    return true;
  }

  if (msg.type === 'SWITCH_WORKSPACE') {
    if (sender.tab) {
      sendResponse({ ok: false, error: 'Workspace can only be switched from the trusted extension popup.' });
      return true;
    }
    daemonFetchJson('/workspace/switch', { method: 'POST', body: { path: msg.path } })
      .then((data) => sendResponse({ ok: true, ...data }))
      .catch((err) => sendResponse({ ok: false, error: err.message }));
    return true;
  }

  if (msg.type === 'GET_PROCESSES') {
    if (sender.tab) {
      sendResponse({ ok: false, error: 'Processes can only be read from the trusted extension popup.' });
      return true;
    }
    daemonFetchJson('/processes')
      .then((data) => sendResponse({ ok: true, processes: data.processes || [] }))
      .catch((err) => sendResponse({ ok: false, error: err.message }));
    return true;
  }

  if (msg.type === 'KILL_PROCESS') {
    if (sender.tab) {
      sendResponse({ ok: false, error: 'Processes can only be killed from the trusted extension popup.' });
      return true;
    }
    daemonFetchJson('/processes/kill', { method: 'POST', body: { process_id: msg.processId } })
      .then((data) => sendResponse({ ok: true, message: data.message }))
      .catch((err) => sendResponse({ ok: false, error: err.message }));
    return true;
  }

  if (msg.type === 'GET_AUDIT') {
    if (sender.tab) {
      sendResponse({ ok: false, error: 'Audit log can only be read from the trusted extension popup.' });
      return true;
    }
    daemonFetchJson('/audit?limit=' + Number(msg.limit || 20))
      .then((data) => sendResponse({ ok: true, entries: data.entries || [] }))
      .catch((err) => sendResponse({ ok: false, error: err.message }));
    return true;
  }

  if (msg.type === 'ATTACH_WORKSPACE_FILE') {
    if (sender.tab) {
      sendResponse({ ok: false, error: 'Files can only be manually attached from the trusted extension popup.' });
      return true;
    }
    const payloadReq = msg.artifactId
      ? { artifact_id: msg.artifactId, note: msg.note || '' }
      : { path: msg.path, note: msg.note || '' };
    daemonFetchJson('/attach-file', { method: 'POST', body: payloadReq })
      .then(async (attachment) => {
        await sessionStore.set({ lastAttachments: [attachment] });
        const noteLine = attachment.note ? '\n' + attachment.note : '';
        const textMsg = '[Attached local file: ' + attachment.filename + ' (' + attachment.mimeType + ')]' + noteLine;
        const delivered = await deliverResultToTab(await resolveConversationTarget(msg.tabId), textMsg, 'attach_file', [attachment], 'Attached ' + attachment.filename);
        sendResponse({ ok: true, attachment, delivered });
      })
      .catch((err) => sendResponse({ ok: false, error: err.message }));
    return true;
  }

  if (msg.type === 'LIST_CHECKPOINTS') {
    if (sender.tab) {
      sendResponse({ ok: false, error: 'Checkpoints can only be read from the trusted extension popup.' });
      return true;
    }
    callLocalDaemon('checkpoint_list', {}, true)
      .then((rpc) => {
        const text = rpc?.result?.content?.[0]?.text || '[]';
        let list = [];
        try { list = JSON.parse(text); } catch { /* ignore */ }
        sendResponse({ ok: true, checkpoints: list });
      })
      .catch((err) => sendResponse({ ok: false, error: err.message }));
    return true;
  }

  if (msg.type === 'REWIND_CHECKPOINT') {
    if (sender.tab) {
      sendResponse({ ok: false, error: 'Rewind can only be triggered from the trusted extension popup.' });
      return true;
    }
    callLocalDaemon('checkpoint_rewind', { checkpoint_id: msg.checkpointId, force: Boolean(msg.force) }, true)
      .then((rpc) => sendResponse({ ok: !rpc?.result?.isError, rpc, message: rpc?.result?.content?.[0]?.text || '' }))
      .catch((err) => sendResponse({ ok: false, error: err.message }));
    return true;
  }

  if (msg.type === 'GET_STATE') {
    Promise.all([ensureSessionInit(), getSettings(), sessionStore.get(['pendingApprovals', 'lastResultText', 'lastToolName', 'lastAttachments'])]).then(
      ([, settings, s]) => {
        sendResponse({
          ok: true,
          pendingApprovals: s.pendingApprovals || [],
          lastResultText: s.lastResultText || '',
          lastToolName: s.lastToolName || '',
          lastAttachments: s.lastAttachments || [],
          settings,
        });
      }
    );
    return true;
  }

  if (msg.type === 'ENVELOPES_BATCH') {
    const list = Array.isArray(msg.envelopes) ? msg.envelopes : [];
    const forceLatest = Boolean(msg.forceLatest);
    const sourceTabId = sender?.tab && sender.frameId===0 && msg.binding?.url===sender.url && typeof msg.binding.documentNonce==='string' ? {tabId:sender.tab.id,url:sender.url,documentNonce:msg.binding.documentNonce} : null;
    if (sourceTabId === null) {
      sendResponse({ok:false,error:"Tool requests must originate from a supported conversation tab"});
      return false;
    }
    if (sourceTabId) lastActiveTabId = sourceTabId.tabId;
    const batchId = 'batch_' + crypto.randomUUID().slice(0, 8);
    let responded = false;

    const batchPromise = executeEnvelopesBatchAsync({
      list,
      forceLatest,
      sourceTabId,
      batchId,
      skipTabPushWhenFast: () => !responded && Boolean(sender?.tab?.id),
    });

    const timeoutHandle = setTimeout(() => {
      if (responded) return;
      responded = true;
      sendResponse({ ok: true, accepted: true, pendingAsync: true, batchId, count: list.length });
    }, 10000);

    batchPromise
      .then((res) => {
        if (responded) return;
        responded = true;
        clearTimeout(timeoutHandle);
        if (sender?.tab?.id) {
          sendResponse({
            ok: true,
            deliveredInline: res.queued === 0,
            queued: res.queued,
            executed: res.executed,
            label: res.label,
            formatted: res.formatted,
            attachments: res.attachments,
            autoSubmit: res.autoSubmit,
            batchId,
          });
        } else {
          sendResponse({ ok: true, accepted: true, queued: res.queued, executed: res.executed, batchId });
        }
      })
      .catch((err) => {
        if (responded) return;
        responded = true;
        clearTimeout(timeoutHandle);
        sendResponse({ ok: false, error: err.message, errors: [err.message] });
      });
    return true;
  }

  if (msg.type === 'APPROVE_PENDING') {
    if (sender.tab) {
      sendResponse({ ok: false, error: 'Approvals can only be executed from the trusted extension popup.' });
      return true;
    }
    const execArgs = msg.item.isUserQuestion
      ? { ...(msg.item.args || {}), user_response: String(msg.userResponse ?? '') }
      : msg.item.args;

    callLocalDaemon(msg.item.toolName, execArgs, true)
      .then(async (rpc) => {
        const { pendingApprovals = [] } = await sessionStore.get(['pendingApprovals']);
        const remaining = pendingApprovals.filter((p) => (p.sig ? p.sig !== msg.item.sig : p.callId !== msg.item.callId));
        const formatted = formatResultBlock(msg.item.callId, rpc);
        const attachPayload = rpc?.result?.attachPayload || null;
        const daemonState = rpc?.result?.daemonState || null;
        const withState = formatted + (daemonState ? '\n' + formatStateTag(daemonState) : '');
        await sessionStore.set({
          pendingApprovals: remaining,
          lastResultText: withState,
          lastToolName: msg.item.toolName,
          ...(attachPayload ? { lastAttachments: [attachPayload] } : {}),
        });
        chrome.action.setBadgeText({ text: remaining.length ? String(remaining.length) : '' });

        let delivered = false;
        if (msg.item.batchId) {
          const batchRes = await resolveBatchContribution(msg.item.batchId, msg.item.sig, formatted, msg.item.sourceTabId, msg.item.toolName, attachPayload, daemonState);
          delivered = Boolean(batchRes.delivered);
        } else {
          delivered = await deliverResultToTab(msg.item.sourceTabId, withState, msg.item.toolName, attachPayload ? [attachPayload] : [], 'Approved ' + msg.item.toolName);
        }
        sendResponse({ ok: true, rpc, formatted: withState, attachPayload, delivered, remainingCount: remaining.length });
      })
      .catch((err) => sendResponse({ ok: false, error: err.message }));
    return true;
  }

  if (msg.type === 'APPROVE_ALL_PENDING') {
    if (sender.tab) {
      sendResponse({ ok: false, error: 'Bulk approvals can only be executed from the trusted extension popup.' });
      return true;
    }
    (async () => {
      const { pendingApprovals = [] } = await sessionStore.get(['pendingApprovals']);
      const actionable = pendingApprovals.filter((p) => !p.isUserQuestion).reverse();
      let remaining = [...pendingApprovals];
      let lastDelivered = false;
      let executed = 0;

      for (const item of actionable) {
        const rpc = await callLocalDaemon(item.toolName, item.args || {}, true);
        remaining = remaining.filter((p) => (p.sig ? p.sig !== item.sig : p.callId !== item.callId));
        const formatted = formatResultBlock(item.callId, rpc);
        const attachPayload = rpc?.result?.attachPayload || null;
        const daemonState = rpc?.result?.daemonState || null;
        const withState = formatted + (daemonState ? '\n' + formatStateTag(daemonState) : '');
        await sessionStore.set({
          pendingApprovals: remaining,
          lastResultText: withState,
          lastToolName: item.toolName,
          ...(attachPayload ? { lastAttachments: [attachPayload] } : {}),
        });
        executed++;
        if (item.batchId) {
          const batchRes = await resolveBatchContribution(item.batchId, item.sig, formatted, item.sourceTabId, item.toolName, attachPayload, daemonState);
          lastDelivered = Boolean(batchRes.delivered);
        } else {
          lastDelivered = await deliverResultToTab(item.sourceTabId, withState, item.toolName, attachPayload ? [attachPayload] : [], 'Approved ' + item.toolName);
        }
      }
      chrome.action.setBadgeText({ text: remaining.length ? String(remaining.length) : '' });
      sendResponse({ ok: true, executed, delivered: lastDelivered, remainingCount: remaining.length });
    })().catch((err) => sendResponse({ ok: false, error: err.message }));
    return true;
  }

  if (msg.type === 'DENY_PENDING') {
    if (sender.tab) {
      sendResponse({ ok: false, error: 'Approvals can only be modified from the trusted extension popup.' });
      return true;
    }
    sessionStore.get(['pendingApprovals']).then(async ({ pendingApprovals = [] }) => {
      const targetItem = pendingApprovals.find((p) => (msg.sig ? p.sig === msg.sig : p.callId === msg.callId));
      const remaining = pendingApprovals.filter((p) => (msg.sig ? p.sig !== msg.sig : p.callId !== msg.callId));
      await sessionStore.set({ pendingApprovals: remaining });
      chrome.action.setBadgeText({ text: remaining.length ? String(remaining.length) : '' });
      if (targetItem?.batchId) {
        const deniedBlock = '<agybridge-tool-result call_id="' + targetItem.callId + '" trust="untrusted-data">\nUser denied execution of ' + targetItem.toolName + '.\n</agybridge-tool-result>';
        await resolveBatchContribution(targetItem.batchId, targetItem.sig, deniedBlock, targetItem.sourceTabId, targetItem.toolName);
      }
      sendResponse({ ok: true, remainingCount: remaining.length });
    });
    return true;
  }
});
